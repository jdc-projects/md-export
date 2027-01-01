//! Asks a running plugin, and keeps it for the next request if it can take several.

use std::{
    fmt,
    io::{self, BufWriter, Read, Write},
    marker, mem,
    process::{ChildStdin, Command, ExitStatus},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use md_export_contract::CONTRACT;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Serializer, ser::Formatter};
use tracing::debug;

use crate::running::Running;

/// The most a plugin may answer.
const LARGEST_ANSWER: usize = 1 << 30;
/// As much of the end of a plugin's log as is kept.
const LARGEST_LOG: usize = 1 << 20;
/// Between looks at whether a plugin has ended.
const PAUSE: Duration = Duration::from_millis(2);
/// How long what a plugin wrote may take to arrive once it has ended, and the end of a request to be read once it has answered.
const GRACE: Duration = Duration::from_secs(1);
/// Lines of a plugin's log in the message about its failure.
const LOG_LINES: usize = 20;
/// Characters of each, as a line may hold the whole document.
const LOG_WIDTH: usize = 300;

/// Writes a request.
pub(crate) type Send =
    Arc<dyn Fn(&mut BufWriter<ChildStdin>) -> io::Result<()> + marker::Send + Sync>;

/// Programs of all plugins that wait for a request, each with the number of its plugin. The one that has waited longest is first.
static WAITING: Mutex<Vec<(usize, Worker)>> = Mutex::new(vec![]);
/// How many may wait, as each needs memory and four open files, of which some systems allow only 256.
const MOST_WAITING: usize = 16;
/// How many requests each answers, as some libraries keep a little of each.
const MOST_ANSWERS: usize = 200;

/// The programs of one plugin that wait for a request. They end with it.
pub(crate) struct Idle(usize);

impl fmt::Debug for Idle {
    /// Without the number, which says nothing about the plugin.
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("Idle")
    }
}

impl Default for Idle {
    fn default() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.limit(0);
    }
}

pub(crate) struct Asking<'a> {
    pub(crate) plugin: &'a str,
    pub(crate) timeout: Duration,
    /// How much of that is already gone.
    pub(crate) used: Duration,
    /// Where to keep the program, if it can take several requests.
    pub(crate) idle: Option<&'a Idle>,
}

impl Asking<'_> {
    /// The answer, and how many bytes it was. `command` starts another program, if none is free.
    pub(crate) fn ask<R: DeserializeOwned>(
        mut self,
        command: impl Fn() -> Command,
        write: Send,
    ) -> Result<(R, usize), String> {
        let start = Instant::now();
        if let Some(mut worker) = self.idle.and_then(Idle::take) {
            match self.ask_one(&mut worker, Arc::clone(&write)) {
                Ok(answer) => {
                    self.keep(worker);
                    return Ok(answer);
                }
                Err(Failure::Late(message)) => return Err(message),
                // What it kept from the files before may be why.
                Err(Failure::Other(message)) => {
                    debug!(
                        plugin = self.plugin,
                        "asked again in a new process: {message}"
                    );
                }
            }
            self.used += start.elapsed();
        }
        let mut worker = Worker::start(command())?;
        let answer = self.ask_one(&mut worker, write).map_err(Failure::message)?;
        self.keep(worker);
        Ok(answer)
    }

    fn keep(&self, mut worker: Worker) {
        if let Some(idle) = self.idle
            && worker.is_ready()
        {
            idle.keep(worker);
        }
    }

    fn ask_one<R: DeserializeOwned>(
        &self,
        worker: &mut Worker,
        write: Send,
    ) -> Result<(R, usize), Failure> {
        // What came after its last answer is not about this request.
        let late = worker.log.take();
        if !late.is_empty() {
            let late = String::from_utf8_lossy(&late);
            debug!(plugin = self.plugin, "after an earlier answer: {late}");
        }
        worker.send(write, self.idle.is_some());
        let end = self.wait(worker);
        if !matches!(end, Ok(End::Answered)) {
            worker.stop();
        }
        let answer = match end {
            Ok(End::Ended(status)) if !status.success() => {
                Err(Failure::Other(format!("failed ({status})")))
            }
            Ok(_) => {
                let output = worker.output.take();
                let answer = read_answer(&output).map_err(Failure::Other);
                answer.map(|answer| (answer, output.len()))
            }
            Err(failure) => Err(failure),
        };
        if answer.is_err() && worker.running.is_some() {
            worker.stop(); // after which all that it said has arrived
        }
        let log = String::from_utf8_lossy(&worker.log.take()).into_owned();
        if !log.is_empty() {
            debug!(plugin = self.plugin, "{log}");
        }
        answer.map_err(|failure| match failure {
            Failure::Late(message) => Failure::Late(explain(message, &log)),
            Failure::Other(message) => Failure::Other(explain(message, &log)),
        })
    }

    fn wait(&self, worker: &mut Worker) -> Result<End, Failure> {
        let start = Instant::now();
        loop {
            if self.idle.is_some() && worker.output.has_line() {
                return Ok(End::Answered);
            }
            let status = worker.running.as_mut().map(Running::try_wait);
            let status = status
                .transpose()
                .map_err(|e| Failure::Other(e.to_string()))?;
            if let Some(status) = status.flatten() {
                return Ok(End::Ended(status));
            }
            if self.used + start.elapsed() >= self.timeout {
                return Err(Failure::Late(format!(
                    "took longer than {:?}",
                    self.timeout
                )));
            }
            worker.output.wait(PAUSE);
        }
    }
}

enum End {
    /// It runs on.
    Answered,
    Ended(ExitStatus),
}

enum Failure {
    Late(String),
    Other(String),
}

impl Failure {
    fn message(self) -> String {
        let (Self::Late(message) | Self::Other(message)) = self;
        message
    }
}

impl Idle {
    /// One that still runs.
    fn take(&self) -> Option<Worker> {
        loop {
            let mut waiting = lock(&WAITING);
            let last = waiting.iter().rposition(|(plugin, _)| *plugin == self.0)?;
            let (_, mut worker) = waiting.remove(last);
            drop(waiting);
            let is_running = worker.running.as_mut().map(Running::try_wait);
            // More than one answer would be taken for that to the next request.
            if matches!(is_running, Some(Ok(None))) && worker.output.is_empty() {
                return Some(worker);
            }
        }
    }

    /// Ends those that have waited longest, if there are more.
    pub(crate) fn limit(&self, most: usize) {
        let mut waiting = lock(&WAITING);
        let own = waiting.iter().filter(|(plugin, _)| *plugin == self.0);
        let mut excess = own.count().saturating_sub(most);
        let is_one = |(plugin, _): &mut (usize, Worker)| {
            let ends = *plugin == self.0 && excess > 0;
            excess -= usize::from(ends);
            ends
        };
        let ended: Vec<_> = waiting.extract_if(.., is_one).collect();
        drop(waiting);
        drop(ended); // once others can go on
    }

    fn keep(&self, worker: Worker) {
        let mut waiting = lock(&WAITING);
        waiting.push((self.0, worker));
        let longest = (waiting.len() > MOST_WAITING).then(|| waiting.remove(0));
        drop(waiting);
        drop(longest); // once others can go on
    }
}

struct Worker {
    /// Until it is stopped.
    running: Option<Running>,
    stdin: Option<ChildStdin>,
    /// Gives stdin back once it has sent a request.
    sending: Option<JoinHandle<io::Result<Option<ChildStdin>>>>,
    output: Pipe,
    log: Pipe,
    /// How many requests it has had.
    requests: usize,
}

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Worker")
    }
}

impl Worker {
    fn start(command: Command) -> Result<Self, String> {
        let program = command.get_program().to_string_lossy().into_owned();
        let mut running =
            Running::start(command).map_err(|error| format!("cannot start {program}: {error}"))?;
        let pipes = running.pipes();
        Ok(Self {
            running: Some(running),
            stdin: pipes.stdin,
            sending: None,
            output: Pipe::read(pipes.stdout, LARGEST_ANSWER),
            log: Pipe::read(pipes.stderr, LARGEST_LOG),
            requests: 0,
        })
    }

    /// A plugin that stops before reading it all says why itself. Its input ends after this, unless more may follow.
    fn send(&mut self, write: Send, more_may_follow: bool) {
        self.requests += 1;
        let Some(stdin) = self.stdin.take() else {
            return;
        };
        self.sending = Some(thread::spawn(move || {
            // Made here, and not kept: behind the document, it would keep the memory of that from going back to the system on Linux.
            let mut stdin = BufWriter::with_capacity(1 << 16, stdin);
            write(&mut stdin)?;
            // The request can have large pictures.
            drop(write);
            if more_may_follow {
                stdin.write_all(b"\n")?;
            }
            let stdin = stdin.into_inner()?; // once all is written
            Ok(more_may_follow.then_some(stdin))
        }));
    }

    /// Whether it can get another request: it has read all of the last, and said nothing after its answer.
    fn is_ready(&mut self) -> bool {
        if self.requests >= MOST_ANSWERS {
            return false;
        }
        let Some(sending) = self.sending.take() else {
            return false;
        };
        let grace = Instant::now() + GRACE;
        while !sending.is_finished() {
            if Instant::now() >= grace {
                return false;
            }
            thread::yield_now();
        }
        self.stdin = sending.join().ok().and_then(Result::ok).flatten();
        self.stdin.is_some() && self.running.is_some() && self.output.is_empty()
    }

    fn stop(&mut self) {
        self.running = None;
        // A program that got away may keep them open.
        let grace = Instant::now() + GRACE;
        while !(self.output.is_done() && self.log.is_done()) && Instant::now() < grace {
            thread::sleep(PAUSE);
        }
    }
}

/// What a plugin writes, read in a thread so that it never has to wait.
struct Pipe {
    shared: Arc<(Mutex<Written>, Condvar)>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
struct Written {
    data: Vec<u8>,
    has_line: bool,
}

impl Pipe {
    /// Keeps the last `most` bytes, or slightly more.
    fn read(from: Option<impl Read + marker::Send + 'static>, most: usize) -> Self {
        let shared: Arc<(Mutex<Written>, Condvar)> = Arc::default();
        let kept = Arc::clone(&shared);
        let thread = thread::spawn(move || {
            let (written, arrived) = &*kept;
            let Some(mut from) = from else { return };
            let mut chunk = vec![0; 1 << 16];
            while let Ok(length @ 1..) = from.read(&mut chunk) {
                let mut written = lock(written);
                written.data.extend_from_slice(&chunk[..length]);
                written.has_line |= chunk[..length].contains(&b'\n');
                keep_last(&mut written.data, most);
                arrived.notify_all();
            }
            arrived.notify_all();
        });
        Self { shared, thread }
    }

    fn is_done(&self) -> bool {
        self.thread.is_finished()
    }

    fn has_line(&self) -> bool {
        lock(&self.shared.0).has_line
    }

    fn is_empty(&self) -> bool {
        lock(&self.shared.0).data.is_empty()
    }

    /// Until something arrives, but no longer than `most`.
    fn wait(&self, most: Duration) {
        let (written, arrived) = &*self.shared;
        let written = lock(written);
        let _ = arrived.wait_timeout(written, most);
    }

    fn take(&self) -> Vec<u8> {
        mem::take(&mut *lock(&self.shared.0)).data
    }
}

/// Not every time there is one byte too many, as it moves all the rest.
fn keep_last(data: &mut Vec<u8>, most: usize) {
    let excess = data.len().saturating_sub(most);
    if excess > most / 4 {
        data.drain(..excess);
    }
}

pub(crate) fn lock<T>(data: &Mutex<T>) -> MutexGuard<'_, T> {
    data.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The part of an answer that says how to read the rest.
#[derive(Deserialize)]
struct Version {
    contract: u32,
}

/// Writes JSON without the two characters besides line breaks that some languages end a line at.
struct OneLine;

impl Formatter for OneLine {
    fn write_string_fragment<W: Write + ?Sized>(
        &mut self,
        to: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        // Most text, such as that of pictures, has none of the characters that start with this byte.
        if !fragment.as_bytes().contains(&0xe2) {
            return to.write_all(fragment.as_bytes());
        }
        for part in fragment.split_inclusive(['\u{2028}', '\u{2029}']) {
            let text = part.trim_end_matches(['\u{2028}', '\u{2029}']);
            to.write_all(text.as_bytes())?;
            for end in part[text.len()..].chars() {
                write!(to, "\\u{:04x}", u32::from(end))?;
            }
        }
        Ok(())
    }
}

pub(crate) fn write_line(to: impl Write, request: &impl Serialize) -> io::Result<()> {
    Ok(request.serialize(&mut Serializer::with_formatter(to, OneLine))?)
}

fn read_answer<R: DeserializeOwned>(output: &[u8]) -> Result<R, String> {
    if output.len() >= LARGEST_ANSWER {
        return Err("answered with more than 1 GB".into());
    }
    let invalid = |error| format!("invalid answer: {error}");
    let Version { contract } = serde_json::from_slice(output).map_err(invalid)?;
    if contract != CONTRACT {
        return Err(format!("answered in contract {contract}, not {CONTRACT}"));
    }
    serde_json::from_slice(output).map_err(invalid)
}

/// Adds the last of what the plugin logged.
fn explain(message: String, log: &str) -> String {
    let lines: Vec<_> = log.trim().lines().collect();
    let last = &lines[lines.len().saturating_sub(LOG_LINES)..];
    let last: Vec<String> = last
        .iter()
        .map(|line| {
            let shown = line.chars().filter(|c| !c.is_control() || *c == '\t');
            shown.take(LOG_WIDTH).collect()
        })
        .collect();
    let last = last.join("\n");
    match lines.len() {
        0 => message,
        1 => format!("{message}: {last}"),
        _ => format!("{message}; its log ends:\n{last}"),
    }
}
