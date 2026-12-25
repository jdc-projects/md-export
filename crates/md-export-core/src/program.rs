//! Runs plugins, which are separate programs.

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use md_export_contract::{
    CONTRACT, Match, RenderRequest, RenderResponse, Request, Response, Syntax,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use tracing::debug;

use crate::{SettingsFormat, Transform, format::check_filled};

/// The most a plugin may answer.
const LARGEST_ANSWER: usize = 1 << 30;
/// As much of the end of a plugin's log as is kept.
const LARGEST_LOG: usize = 1 << 20;
/// Between looks at whether a plugin has ended.
const PAUSE: Duration = Duration::from_millis(2);
/// How long what a plugin wrote may take to arrive once it has ended.
const GRACE: Duration = Duration::from_secs(1);
const LARGEST_MANIFEST: u64 = 1 << 20;
/// Lines of a plugin's log in the message about its failure.
const LOG_LINES: usize = 20;
/// Characters of each, as a line may hold the whole document.
const LOG_WIDTH: usize = 300;
const MANIFESTS: [&str; 3] = [
    "md-export-plugin.yaml",
    "md-export-plugin.yml",
    "md-export-plugin.toml",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Transform,
    Renderer,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub(crate) name: String,
    pub(crate) kind: Kind,
    #[serde(default, rename = "match")]
    matches: Vec<Match>,
    /// Syntax to read documents with, for it to match.
    #[serde(default)]
    pub(crate) syntax: Vec<Syntax>,
    pub(crate) format: Option<String>,
    /// A program and its arguments, or else a runtime that comes with md-export and a script for it.
    #[serde(default)]
    command: Vec<String>,
    runtime: Option<Runtime>,
    main: Option<String>,
    #[serde(default = "yes")]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) priority: i64,
    pub(crate) timeout: Option<String>,
    #[serde(default)]
    pub(crate) defaults: Map<String, Value>,
    /// Options without a default.
    #[serde(default)]
    pub(crate) required: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Runtime {
    Bun,
}

fn yes() -> bool {
    true
}

impl Manifest {
    fn read(folder: &Path) -> Result<Self, String> {
        let found: Vec<_> = MANIFESTS
            .into_iter()
            .filter(|name| folder.join(name).exists())
            .collect();
        let name = match found[..] {
            [] => return Err(format!("has no {}", MANIFESTS[0])),
            [name] => name,
            [one, other, ..] => return Err(format!("has both {one} and {other}; remove one")),
        };
        let manifest = Self::parse(&folder.join(name));
        manifest.map_err(|message| format!("{name}: {message}"))
    }

    fn parse(path: &Path) -> Result<Self, String> {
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
        let mut settings = settings;
        settings.remove("contract");
        let manifest: Self = serde_json::from_value(settings.into()).map_err(|e| e.to_string())?;
        manifest.check()?;
        Ok(manifest)
    }

    fn check(&self) -> Result<(), String> {
        match (self.kind, self.matches.is_empty(), &self.format) {
            (Kind::Transform, false, None) => {}
            (Kind::Transform, ..) => return Err("a transform needs `match`, not `format`".into()),
            (Kind::Renderer, ..) if !self.syntax.is_empty() => {
                return Err("only a transform can have `syntax`".into());
            }
            (Kind::Renderer, true, Some(format)) if is_extension(format) => {}
            (Kind::Renderer, true, Some(format)) => {
                return Err(format!("{format:?} is not lowercase letters and digits"));
            }
            (Kind::Renderer, ..) => return Err("a renderer needs `format`, not `match`".into()),
        }
        self.matches.iter().try_for_each(Match::check)?;
        match (self.command.is_empty(), self.runtime, &self.main) {
            (false, None, None) | (true, Some(_), Some(_)) => Ok(()),
            _ => Err("needs either `command`, or `runtime` and `main`".into()),
        }
    }

    /// What both plugins do, of the things that only one can do first.
    pub(crate) fn shares(&self, other: &Self) -> Option<String> {
        if self.kind == Kind::Renderer && self.format == other.format {
            let format = self.format.as_deref().unwrap_or_default();
            return Some(format!("write {format}"));
        }
        let mut languages = self.languages();
        let shared = languages.find(|language| {
            let mut others = other.languages();
            others.any(|other| other.eq_ignore_ascii_case(language))
        })?;
        Some(format!("match {shared} code"))
    }

    fn languages(&self) -> impl Iterator<Item = &str> {
        let matches = self.matches.iter();
        matches.filter_map(|wanted| wanted.lang.as_deref())
    }
}

fn is_extension(format: &str) -> bool {
    let is_right = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    !format.is_empty() && format.chars().all(is_right)
}

#[derive(Clone, Debug)]
pub(crate) struct Program {
    pub(crate) manifest: Manifest,
    folder: PathBuf,
    runtimes: PathBuf,
    pub(crate) timeout: Duration,
}

#[derive(Serialize)]
struct Message<'a, T> {
    contract: u32,
    kind: &'a str,
    #[serde(flatten)]
    request: &'a T,
}

/// The part of an answer that says how to read the rest.
#[derive(Deserialize)]
struct Version {
    contract: u32,
}

impl Program {
    /// Reads the manifest in `folder`, for the plugin that a config calls `name`.
    pub(crate) fn find(name: &str, folder: &Path, runtimes: &Path) -> Result<Self, String> {
        // Not `canonicalize`, whose paths on Windows some programs cannot use.
        let absolute = |path: &Path| std::path::absolute(path).map_err(|e| e.to_string());
        let folder = absolute(folder)?;
        let fail = |message: String| format!("{}: {message}", folder.display());
        if !folder.is_dir() {
            return Err(fail("no such directory".into()));
        }
        let manifest = Manifest::read(&folder).map_err(fail)?;
        if manifest.name != name {
            return Err(fail(format!("the plugin there is {:?}", manifest.name)));
        }
        Ok(Self {
            manifest,
            folder,
            runtimes: absolute(runtimes)?,
            timeout: Duration::ZERO,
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
    fn ask<T: Serialize, R: DeserializeOwned>(
        &self,
        kind: &str,
        request: &T,
        used: Duration,
    ) -> Result<R, String> {
        let message = Message {
            contract: CONTRACT,
            kind,
            request,
        };
        let input = serde_json::to_vec(&message).map_err(|error| error.to_string())?;
        let mut command = self.command();
        let mut child = command.spawn().map_err(|error| {
            let program = command.get_program().to_string_lossy();
            format!("cannot start {program}: {error}")
        })?;
        let output = Pipe::read(child.stdout.take(), LARGEST_ANSWER);
        let log = Pipe::read(child.stderr.take(), LARGEST_LOG);
        if let Some(stdin) = child.stdin.take() {
            send(stdin, input);
        }
        let status = self.wait(&mut child, used);
        if status.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        // A program it started may keep them open.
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
                read_answer(&output.take())
            } else {
                Err(format!("failed ({status})"))
            }
        });
        answer.map_err(|message| explain(message, &log))
    }

    fn wait(&self, child: &mut Child, used: Duration) -> Result<ExitStatus, String> {
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                return Ok(status);
            }
            if used + start.elapsed() >= self.timeout {
                return Err(format!("took longer than {:?}", self.timeout));
            }
            thread::sleep(PAUSE);
        }
    }

    pub(crate) fn render(&self, request: &RenderRequest) -> Result<RenderResponse, String> {
        self.ask("render", request, Duration::ZERO)
    }
}

fn lock(data: &Mutex<Vec<u8>>) -> MutexGuard<'_, Vec<u8>> {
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
        let data = Arc::default();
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

/// A plugin that stops before reading it all says why itself.
fn send(mut stdin: ChildStdin, input: Vec<u8>) {
    thread::spawn(move || stdin.write_all(&input));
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
        self.ask("transform", request, used)
    }
}
