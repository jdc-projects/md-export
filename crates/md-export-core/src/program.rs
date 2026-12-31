//! Runs plugins, which are separate programs.

use std::{
    collections::HashMap,
    fs,
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::{ChildStdin, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use md_export_contract::{
    CONTRACT, Manifest, Match, Message, RenderRequest, RenderResponse, Request, Response, Runtime,
};
use serde::{Deserialize, de::DeserializeOwned};
use tracing::debug;

use crate::{SettingsFormat, Transform, files::Listener, format::check_filled, running::Running};

/// The most a plugin may answer.
const LARGEST_ANSWER: usize = 1 << 30;
/// As much of the end of a plugin's log as is kept.
const LARGEST_LOG: usize = 1 << 20;
/// How many bytes of a transform's requests and answers to keep, which only helps if somebody asks the same again.
const MOST_KEPT: usize = 1 << 26;
/// Between looks at whether a plugin has ended.
const PAUSE: Duration = Duration::from_millis(2);
/// How long what a plugin wrote may take to arrive once it has ended.
const GRACE: Duration = Duration::from_secs(1);
const LARGEST_MANIFEST: u64 = 1 << 20;
/// Lines of a plugin's log in the message about its failure.
const LOG_LINES: usize = 20;
/// Characters of each, as a line may hold the whole document.
const LOG_WIDTH: usize = 300;
/// The names a manifest may have.
pub const MANIFESTS: [&str; 3] = [
    "md-export-plugin.yaml",
    "md-export-plugin.yml",
    "md-export-plugin.toml",
];

/// Reads the one manifest in a plugin's directory.
///
/// # Errors
/// If there is not exactly one, or it has a mistake.
pub fn read_manifest(folder: &Path) -> Result<Manifest, String> {
    let found: Vec<_> = MANIFESTS
        .into_iter()
        .filter(|name| folder.join(name).exists())
        .collect();
    let name = match found[..] {
        [] => return Err(format!("has no {}", MANIFESTS[0])),
        [name] => name,
        [one, other, ..] => return Err(format!("has both {one} and {other}; remove one")),
    };
    let manifest = parse_manifest(&folder.join(name));
    manifest.map_err(|message| format!("{name}: {message}"))
}

fn parse_manifest(path: &Path) -> Result<Manifest, String> {
    if !fs::metadata(path).map_err(|e| e.to_string())?.is_file() {
        return Err("not an ordinary file".into());
    }
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut data = vec![];
    file.take(LARGEST_MANIFEST + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > LARGEST_MANIFEST {
        return Err("larger than 1 MB".into());
    }
    let text = String::from_utf8(data).map_err(|_| "not UTF-8 text")?;
    let format = SettingsFormat::of(path).unwrap_or_default();
    let settings = format.read(&text).map_err(|e| e.to_string())?;
    // First, as nothing else can be judged without it.
    match settings.get("contract") {
        Some(contract) if *contract == CONTRACT => {}
        Some(other) => return Err(format!("uses contract {other}, not {CONTRACT}")),
        None => return Err("lacks `contract`".into()),
    }
    check_filled(&settings, "").map_err(|e| e.to_string())?;
    let manifest: Manifest = serde_json::from_value(settings.into()).map_err(|e| e.to_string())?;
    manifest.check()?;
    Ok(manifest)
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) manifest: Manifest,
    pub(crate) folder: PathBuf,
    runtimes: PathBuf,
    pub(crate) timeout: Duration,
    answers: Arc<Answers>,
}

/// What a transform has answered in this run, by the request. Documents that become several formats ask the same each time.
#[derive(Debug, Default)]
struct Answers {
    by_request: Mutex<HashMap<Vec<u8>, Arc<Mutex<Kept>>>>,
    /// The bytes of all that is kept.
    size: AtomicUsize,
}

#[derive(Debug, Default)]
enum Kept {
    /// Nobody has asked yet.
    #[default]
    New,
    Answer(Response),
    /// It failed or is too large, so everyone asks for themselves.
    Nothing,
}

impl Answers {
    /// The answer to this request, from `ask` if there is none yet, which also gives its size. Whoever wants the same meanwhile
    /// waits for it.
    fn get(
        &self,
        request: Vec<u8>,
        ask: impl Fn() -> Result<(Response, usize), String>,
    ) -> Result<Response, String> {
        let ask_alone = || ask().map(|(answer, _)| answer);
        let Some(kept) = self.find(request) else {
            return ask_alone();
        };
        let mut kept = lock(&kept);
        match &*kept {
            Kept::New => {}
            Kept::Answer(answer) => return Ok(answer.clone()),
            Kept::Nothing => {
                drop(kept);
                return ask_alone();
            }
        }
        let result = ask();
        *kept = match &result {
            Ok((answer, size)) if self.has_room(*size) => Kept::Answer(answer.clone()),
            _ => Kept::Nothing,
        };
        result.map(|(answer, _)| answer)
    }

    /// Where the answer is or will be, unless the request is new and there is no room for it.
    fn find(&self, request: Vec<u8>) -> Option<Arc<Mutex<Kept>>> {
        let mut by_request = lock(&self.by_request);
        if let Some(kept) = by_request.get(&request) {
            return Some(Arc::clone(kept));
        }
        self.has_room(request.len())
            .then(|| Arc::clone(by_request.entry(request).or_default()))
    }

    /// Takes the room, if there is enough.
    fn has_room(&self, size: usize) -> bool {
        let add = |all: usize| all.checked_add(size).filter(|all| *all <= MOST_KEPT);
        let all = &self.size;
        all.try_update(Ordering::Relaxed, Ordering::Relaxed, add)
            .is_ok()
    }
}

/// The part of an answer that says how to read the rest.
#[derive(Deserialize)]
struct Version {
    contract: u32,
}

impl Program {
    /// Reads the manifest in `folder`, for the plugin that a config calls `name`.
    pub(crate) fn find(
        name: &str,
        folder: &Path,
        runtimes: &Path,
        listener: &Listener,
    ) -> Result<Self, String> {
        // Not `canonicalize`, whose paths on Windows some programs cannot use.
        let absolute = |path: &Path| std::path::absolute(path).map_err(|e| e.to_string());
        let folder = absolute(folder)?;
        let fail = |message: String| format!("{}: {message}", folder.display());
        listener.tell(&folder);
        if !folder.is_dir() {
            return Err(fail("no such directory".into()));
        }
        for name in MANIFESTS {
            listener.tell(&folder.join(name));
        }
        let manifest = read_manifest(&folder).map_err(fail)?;
        // Such as its script.
        let own = manifest.command.iter().chain(&manifest.main);
        let own = own.map(|part| folder.join(part));
        for file in own.filter(|file| file.is_file()) {
            listener.tell(&file);
        }
        if manifest.name != name {
            return Err(fail(format!("the plugin there is {:?}", manifest.name)));
        }
        Ok(Self {
            manifest,
            folder,
            runtimes: absolute(runtimes)?,
            timeout: Duration::ZERO,
            answers: Arc::default(),
        })
    }

    /// In the plugin's folder if it has a path separator, otherwise on `PATH`.
    fn locate(&self, program: &str) -> PathBuf {
        if !program.contains(std::path::is_separator) {
            return program.into();
        }
        let mut path = self.folder.join(program);
        if path.extension().is_none() {
            path.as_mut_os_string().push(std::env::consts::EXE_SUFFIX);
        }
        path
    }

    fn command(&self) -> Command {
        let mut command = match (self.manifest.runtime, &self.manifest.main) {
            (Some(Runtime::Bun), Some(main)) => self.bun(main),
            _ => Command::new(self.locate(&self.manifest.command[0])),
        };
        command
            .args(self.manifest.command.iter().skip(1))
            .current_dir(&self.folder)
            .env("TZ", "UTC")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// Bun otherwise loads settings from the folder it is in, and installs what is missing.
    fn bun(&self, main: &str) -> Command {
        let program = format!("bun{}", std::env::consts::EXE_SUFFIX);
        let settings = self.runtimes.join("bunfig.toml");
        let mut command = Command::new(self.runtimes.join(program));
        command
            .arg(format!("--config={}", settings.display()))
            .args(["--no-env-file", "--no-install", "run"])
            .arg(self.folder.join(main));
        for (name, _) in std::env::vars_os() {
            let upper = name.to_string_lossy().to_ascii_uppercase();
            if upper.starts_with("BUN_") {
                command.env_remove(name);
            }
        }
        // It would otherwise keep a copy of large scripts for the user.
        command.env("BUN_RUNTIME_TRANSPILER_CACHE_PATH", "0");
        command
    }

    /// `used` is how much of its time limit is already gone.
    /// The answer, and how many bytes it was.
    fn ask<R: DeserializeOwned>(
        &self,
        write: impl FnOnce(&mut BufWriter<ChildStdin>) -> io::Result<()> + Send + 'static,
        used: Duration,
    ) -> Result<(R, usize), String> {
        let command = self.command();
        let program = command.get_program().to_string_lossy().into_owned();
        let mut running =
            Running::start(command).map_err(|error| format!("cannot start {program}: {error}"))?;
        let pipes = running.pipes();
        let output = Pipe::read(pipes.stdout, LARGEST_ANSWER);
        let log = Pipe::read(pipes.stderr, LARGEST_LOG);
        if let Some(stdin) = pipes.stdin {
            // A plugin that stops before reading it all says why itself.
            thread::spawn(move || {
                let mut stdin = BufWriter::with_capacity(1 << 16, stdin);
                write(&mut stdin)?;
                stdin.flush()
            });
        }
        let status = self.wait(&mut running, used);
        drop(running);
        // A program that got away may keep them open.
        let grace = Instant::now() + GRACE;
        while !(output.is_done() && log.is_done()) && Instant::now() < grace {
            thread::sleep(PAUSE);
        }
        let log = String::from_utf8_lossy(&log.take()).into_owned();
        if !log.is_empty() {
            debug!(plugin = self.manifest.name, "{log}");
        }
        let answer = status.and_then(|status| {
            if status.success() {
                let output = output.take();
                read_answer(&output).map(|answer| (answer, output.len()))
            } else {
                Err(format!("failed ({status})"))
            }
        });
        answer.map_err(|message| explain(message, &log))
    }

    fn wait(&self, running: &mut Running, used: Duration) -> Result<ExitStatus, String> {
        let start = Instant::now();
        loop {
            if let Some(status) = running.try_wait().map_err(|e| e.to_string())? {
                return Ok(status);
            }
            if used + start.elapsed() >= self.timeout {
                return Err(format!("took longer than {:?}", self.timeout));
            }
            thread::sleep(PAUSE);
        }
    }

    /// Lets go of the request once it is sent, as it can have large pictures.
    pub(crate) fn render(&self, request: RenderRequest) -> Result<RenderResponse, String> {
        let write = move |to: &mut BufWriter<_>| {
            Ok(serde_json::to_writer(to, &message("render", &request))?)
        };
        let answer = self.ask(write, Duration::ZERO);
        answer.map(|(answer, _)| answer)
    }
}

fn lock<T>(data: &Mutex<T>) -> MutexGuard<'_, T> {
    data.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a plugin writes, read in a thread so that it never has to wait.
struct Pipe {
    data: Arc<Mutex<Vec<u8>>>,
    thread: JoinHandle<()>,
}

impl Pipe {
    /// Keeps the last `most` bytes, or slightly more.
    fn read(from: Option<impl Read + Send + 'static>, most: usize) -> Self {
        let data: Arc<Mutex<Vec<u8>>> = Arc::default();
        let kept = Arc::clone(&data);
        let thread = thread::spawn(move || {
            let Some(mut from) = from else { return };
            let mut chunk = vec![0; 1 << 16];
            while let Ok(length @ 1..) = from.read(&mut chunk) {
                let mut kept = lock(&kept);
                kept.extend_from_slice(&chunk[..length]);
                keep_last(&mut kept, most);
            }
        });
        Self { data, thread }
    }

    fn is_done(&self) -> bool {
        self.thread.is_finished()
    }

    fn take(&self) -> Vec<u8> {
        std::mem::take(&mut *lock(&self.data))
    }
}

/// Not every time there is one byte too many, as it moves all the rest.
fn keep_last(data: &mut Vec<u8>, most: usize) {
    let excess = data.len().saturating_sub(most);
    if excess > most / 4 {
        data.drain(..excess);
    }
}

const fn message<'a, T>(kind: &'a str, request: &'a T) -> Message<'a, &'a T> {
    Message {
        contract: CONTRACT,
        kind,
        request,
    }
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

impl Transform for Program {
    fn name(&self) -> &str {
        &self.manifest.name
    }

    fn matches(&self) -> &[Match] {
        &self.manifest.matches
    }

    fn run(&self, request: &Request, used: Duration) -> Result<Response, String> {
        let key = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        let ask = || {
            let input = serde_json::to_vec(&message("transform", request));
            let input = input.map_err(|error| error.to_string())?;
            self.ask(move |to| to.write_all(&input), used)
        };
        self.answers.get(key, ask)
    }
}
