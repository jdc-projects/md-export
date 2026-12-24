//! Runs plugins, which are separate programs.

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use md_export_contract::{CONTRACT, Match, RenderRequest, RenderResponse, Request, Response};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use tracing::debug;

use crate::{Error, SettingsFormat, Transform, config::wrong};

/// The most a plugin may answer.
const LARGEST: u64 = 1 << 30;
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
    contract: u32,
    pub(crate) name: String,
    pub(crate) kind: Kind,
    #[serde(default, rename = "match")]
    matches: Vec<Match>,
    pub(crate) format: Option<String>,
    /// A program and its arguments, or else a runtime that comes with md-export and a script for it.
    #[serde(default)]
    command: Vec<String>,
    runtime: Option<String>,
    main: Option<String>,
    #[serde(default = "yes")]
    pub(crate) enabled: bool,
    #[serde(default)]
    pub(crate) defaults: Map<String, Value>,
}

fn yes() -> bool {
    true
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

impl Program {
    /// Reads the manifest in `folder`, for the plugin that a config calls `name`.
    pub(crate) fn find(name: &str, folder: &Path, runtimes: &Path) -> Result<Self, Error> {
        let key = format!("plugins.{name}.path");
        let fail = |message: String| wrong(&key, message);
        let folder = folder
            .canonicalize()
            .map_err(|error| fail(format!("{}: {error}", folder.display())))?;
        let mut found = MANIFESTS.iter().map(|name| folder.join(name));
        let path = found
            .find(|path| path.exists())
            .ok_or_else(|| fail(format!("{} has no {}", folder.display(), MANIFESTS[0])))?;
        let text = std::fs::read_to_string(&path).map_err(|error| fail(error.to_string()))?;
        let format = SettingsFormat::of(&path).unwrap_or_default();
        let manifest = format.read(&text)?;
        let manifest: Manifest = serde_json::from_value(manifest.into())
            .map_err(|error| fail(format!("{}: {error}", path.display())))?;
        if manifest.contract != CONTRACT {
            let message = format!("uses contract {}, not {CONTRACT}", manifest.contract);
            return Err(fail(message));
        }
        if manifest.name != name {
            return Err(fail(format!("the plugin there is {:?}", manifest.name)));
        }
        Ok(Self {
            manifest,
            folder,
            runtimes: runtimes.into(),
            timeout: Duration::ZERO,
        })
    }

    /// In the plugin's folder if it has a path separator, otherwise on `PATH`.
    fn locate(&self, program: &str) -> PathBuf {
        if !program.contains(['/', '\\']) {
            return program.into();
        }
        let mut path = self.folder.join(program);
        if !path.exists() {
            path.as_mut_os_string().push(std::env::consts::EXE_SUFFIX);
        }
        path
    }

    fn command(&self) -> Result<Command, String> {
        let mut command = match (&self.manifest.runtime, &self.manifest.main) {
            (Some(runtime), Some(main)) if runtime == "bun" => {
                let program = format!("bun{}", std::env::consts::EXE_SUFFIX);
                let mut command = Command::new(self.runtimes.join(program));
                // Bun otherwise loads settings from the folder it is in, and installs what is missing.
                command
                    .arg(format!(
                        "--config={}",
                        self.runtimes.join("bunfig.toml").display()
                    ))
                    .args(["--no-env-file", "--no-install", "run"])
                    .arg(self.folder.join(main));
                command
            }
            (Some(runtime), _) => return Err(format!("needs the runtime {runtime:?}")),
            _ => {
                let (program, arguments) =
                    self.manifest.command.split_first().ok_or("no command")?;
                let mut command = Command::new(self.locate(program));
                command.args(arguments);
                command
            }
        };
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("BUN_") {
                command.env_remove(name);
            }
        }
        command
            .current_dir(&self.folder)
            .env("TZ", "UTC")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(command)
    }

    fn ask<T: Serialize, R: DeserializeOwned>(&self, kind: &str, request: &T) -> Result<R, String> {
        let message = Message {
            contract: CONTRACT,
            kind,
            request,
        };
        let input = serde_json::to_vec(&message).map_err(|error| error.to_string())?;
        let mut command = self.command()?;
        let mut child = command.spawn().map_err(|error| {
            let program = command.get_program().to_string_lossy();
            format!("cannot start {program}: {error}")
        })?;
        let output = self.talk(&mut child, &input);
        if output.is_err() {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        let (output, log) = output?;
        let log = String::from_utf8_lossy(&log);
        if !log.is_empty() {
            debug!(plugin = self.manifest.name, "{log}");
        }
        if !status.success() {
            let last = log.lines().rfind(|line| !line.trim().is_empty());
            return Err(format!("{status}: {}", last.unwrap_or("no message")));
        }
        serde_json::from_slice(&output).map_err(|error| format!("invalid answer: {error}"))
    }

    /// Sends the input while reading what comes back, as either pipe can fill up.
    fn talk(&self, child: &mut Child, input: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take().ok_or("no stderr")?;
        let read = |from: Box<dyn Read + Send>| {
            let (send, receive) = mpsc::channel();
            thread::spawn(move || {
                let mut data = vec![];
                let result = from.take(LARGEST).read_to_end(&mut data).map(|_| data);
                let _ = send.send(result);
            });
            receive
        };
        let output = read(Box::new(stdout));
        let log = read(Box::new(stderr));
        let input = input.to_vec();
        // One that stops early says why itself.
        thread::spawn(move || stdin.write_all(&input));
        let late = |_| format!("took longer than {:?}", self.timeout);
        let output = output.recv_timeout(self.timeout).map_err(late)?;
        let output = output.map_err(|error| error.to_string())?;
        let log = log.recv_timeout(Duration::from_secs(1));
        Ok((output, log.ok().and_then(Result::ok).unwrap_or_default()))
    }

    pub(crate) fn render(&self, request: &RenderRequest) -> Result<RenderResponse, String> {
        self.ask("render", request)
    }
}

impl Transform for Program {
    fn name(&self) -> &str {
        &self.manifest.name
    }

    fn matches(&self) -> &[Match] {
        &self.manifest.matches
    }

    fn run(&self, request: &Request) -> Result<Response, String> {
        self.ask("transform", request)
    }
}
