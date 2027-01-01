//! Runs plugins, which are separate programs.

use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use md_export_contract::{
    CONTRACT, Manifest, Match, Message, RenderRequest, RenderResponse, Request, Response, Runtime,
};
use serde::de::DeserializeOwned;

use crate::{
    SettingsFormat, Transform,
    files::Listener,
    format::check_filled,
    worker::{Asking, Idle, Send, lock, write_line},
};

/// How many bytes of a transform's requests and answers to keep, which only helps if somebody asks the same again.
const MOST_KEPT: usize = 1 << 26;
const LARGEST_MANIFEST: u64 = 1 << 20;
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
    /// Those that wait for the next request.
    idle: Arc<Idle>,
    left: Arc<Left>,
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

/// How many documents of this run a plugin is not past yet. Until somebody says how many come, nobody knows.
#[derive(Debug, Default)]
struct Left(Mutex<Option<usize>>);

/// A document that is at a plugin. Once it is dropped, it is past it, and no more of the plugin's processes wait than can have
/// something to do, as each holds much memory.
pub(crate) struct UnderWay<'a>(&'a Program);

impl Drop for UnderWay<'_> {
    fn drop(&mut self) {
        let Some(left) = &mut *lock(&self.0.left.0) else {
            return;
        };
        *left = left.saturating_sub(1);
        self.0.idle.limit(*left);
    }
}

impl Program {
    /// Says that so many more documents will come to it.
    pub(crate) fn expect(&self, documents: usize) {
        *lock(&self.left.0).get_or_insert_default() += documents;
    }

    pub(crate) fn start(&self) -> UnderWay<'_> {
        UnderWay(self)
    }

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
            idle: Arc::default(),
            left: Arc::default(),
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

    /// The answer, and how many bytes it was. `used` is how much of its time limit is already gone.
    fn ask<R: DeserializeOwned>(&self, write: Send, used: Duration) -> Result<(R, usize), String> {
        let asking = Asking {
            plugin: &self.manifest.name,
            timeout: self.timeout,
            used,
            idle: self.manifest.reuse.then_some(&*self.idle),
        };
        asking.ask(|| self.command(), write)
    }

    /// Lets go of the request once it is sent, as it can have large pictures, unless it may have to be sent again.
    pub(crate) fn render(&self, request: RenderRequest) -> Result<RenderResponse, String> {
        let _under_way = self.start();
        let write: Send = Arc::new(move |to| write_line(to, &message("render", &request)));
        let answer = self.ask(write, Duration::ZERO);
        answer.map(|(answer, _)| answer)
    }
}

const fn message<'a, T>(kind: &'a str, request: &'a T) -> Message<'a, &'a T> {
    Message {
        contract: CONTRACT,
        kind,
        request,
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
            let mut input = vec![];
            write_line(&mut input, &message("transform", request))
                .map_err(|error| error.to_string())?;
            self.ask(Arc::new(move |to| to.write_all(&input)), used)
        };
        self.answers.get(key, ask)
    }
}
