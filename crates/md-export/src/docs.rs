//! Opens the docs that this version came with.

use std::{
    env,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use tracing::warn;

use crate::{Failure, config::program_folder, plugins::print};

/// How long a command that starts a browser may take to fail. One still running then may be the browser itself.
const TIME_TO_FAIL: Duration = Duration::from_secs(3);

pub(crate) fn run(is_path: bool) -> Result<(), Failure> {
    let folder = program_folder().map_err(|error| Failure::Document(error.to_string()))?;
    let page = folder.join("docs.html");
    if !page.is_file() {
        return Err(Failure::Document(format!(
            "{}: not found; the docs of the latest version are at https://md-export.jdc-projects.dev",
            page.display()
        )));
    }
    if !is_path && !open(&page) {
        warn!("cannot open a browser; the docs are in this file:");
    }
    print(&format!("{}\n", page.display()))
}

/// Whether something that opens `page` was started.
fn open(page: &Path) -> bool {
    let chosen = env::var_os("BROWSER").filter(|browser| !browser.is_empty());
    let chosen = chosen.and_then(|browser| find(&browser));
    chosen.is_some_and(|browser| starts(Command::new(browser).arg(page)))
        || system().is_some_and(|mut command| starts(command.arg(page)))
}

/// The system's own command, by its full path where that is known, so that nothing else is started instead.
fn system() -> Option<Command> {
    if cfg!(target_os = "macos") {
        return Some(Command::new("/usr/bin/open"));
    }
    if cfg!(windows) {
        let windows = env::var_os("SystemRoot")?;
        return Some(Command::new(Path::new(&windows).join("explorer.exe")));
    }
    // Without a screen it could start a browser in the terminal.
    let has_screen = ["DISPLAY", "WAYLAND_DISPLAY"]
        .map(env::var_os)
        .iter()
        .flatten()
        .any(|name| !name.is_empty());
    has_screen.then(|| find(OsStr::new("xdg-open")).map(Command::new))?
}

/// The full path of a program. Never one in the current directory, which `PATH` can name too.
fn find(name: &OsStr) -> Option<PathBuf> {
    let name = Path::new(name);
    if name.is_absolute() {
        return Some(name.into());
    }
    let name = match name.extension() {
        None if cfg!(windows) => name.with_extension("exe"),
        _ => name.into(),
    };
    let is_name = name.components().count() == 1;
    let folders = env::var_os("PATH").filter(|_| is_name)?;
    env::split_paths(&folders)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(&name))
        .find(|program| program.is_file())
}

fn starts(command: &mut Command) -> bool {
    let command = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let start = Instant::now();
    while start.elapsed() < TIME_TO_FAIL {
        match child.try_wait() {
            Ok(None) => sleep(Duration::from_millis(20)),
            // Windows' own command says 1 whatever happens.
            Ok(Some(status)) => return status.success() || cfg!(windows),
            Err(_) => return false,
        }
    }
    true
}
