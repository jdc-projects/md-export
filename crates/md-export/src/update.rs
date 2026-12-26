//! Updates a copy that the install script installed, by running the script of the newest release.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use semver::Version;
use sha2::{Digest, Sha256};
use tempfile::{NamedTempFile, TempDir};
use tracing::debug;

use crate::{
    Failure,
    config::{folder_in, home_folder, program_folder, shown, without_prefix},
    plugins::{plain, print},
};

const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
/// The install script leaves it above the folder of each version.
const MARK: &str = "installed-by-script";
/// The version of the script's layout, which the mark holds.
const LAYOUT: &str = "1";
const SCRIPT: &str = if cfg!(windows) {
    "install.ps1"
} else {
    "install.sh"
};

pub(crate) fn run(is_check: bool) -> Result<(), Failure> {
    update(is_check).map_err(Failure::Document)
}

fn say(text: &str) -> Result<(), String> {
    print(text).map_err(|failure| failure.message().into())
}

fn update(is_check: bool) -> Result<(), String> {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    let program = program_folder().map_err(|error| format!("installation: {error}"))?;
    let install = Install::of(&program);
    let releases = Releases::find()?;
    let sums = releases.fetch("latest/download/SHA256SUMS")?;
    let sums = String::from_utf8_lossy(&sums);
    let newest = newest(&sums)?;
    if newest.cmp_precedence(&current).is_le() {
        return say(&format!("md-export {current} is up to date\n"));
    }
    let how = install.how_to_update();
    if is_check {
        return say(&format!(
            "md-export {newest} is available, and this is {current}; to update, {how}\n"
        ));
    }
    let Install::Script(root) = install else {
        return Err(format!(
            "only a copy that the install script installed can update itself; for md-export {newest}, {how}"
        ));
    };
    check_root(&root)?;
    let script = releases.fetch(&format!("download/v{newest}/{SCRIPT}"))?;
    check_sum(&script, SCRIPT, &sums)?;
    // Before, as the script then says what it did.
    say(&format!("Updating md-export from {current} to {newest}\n"))?;
    releases.install(&script, &newest)
}

/// How this copy came to be here, by the real path of its folder.
enum Install {
    /// By our script, in this folder.
    Script(PathBuf),
    /// By Homebrew, as this formula.
    Homebrew(String),
    /// By winget, as the package with this ID.
    Winget(String),
    Other,
}

impl Install {
    fn of(program: &Path) -> Self {
        if let Some(root) = program.parent()
            && root.join(MARK).is_file()
        {
            return Self::Script(root.into());
        }
        let parts: Vec<_> = program.iter().map(|part| part.to_string_lossy()).collect();
        let parts: Vec<_> = parts.iter().map(AsRef::as_ref).collect();
        match parts[..] {
            [.., "Cellar", formula, _, "libexec"] => Self::Homebrew(plain(formula)),
            // Below it is the archive's own folder. The name is the ID, `_` and the source it came from.
            [.., "WinGet", "Packages", package] | [.., "WinGet", "Packages", package, _] => {
                let id = package.split_once('_').map_or(package, |(id, _)| id);
                Self::Winget(plain(id))
            }
            _ => Self::Other,
        }
    }

    fn how_to_update(&self) -> String {
        match self {
            Self::Script(_) => "run `md-export update`".into(),
            Self::Homebrew(formula) => format!("run `brew upgrade {formula}`"),
            Self::Winget(id) => format!("run `winget upgrade --id {id} --exact`"),
            Self::Other => format!("see {RELEASES}/latest"),
        }
    }
}

/// Whether the script would update the copy in `root`, and could.
fn check_root(root: &Path) -> Result<(), String> {
    let wrong = |cause: &dyn std::fmt::Display| format!("{}: {cause}", shown(root));
    let layout = fs::read_to_string(root.join(MARK)).map_err(|error| wrong(&error))?;
    if layout.trim() != LAYOUT {
        return Err(wrong(&format!(
            "laid out by another version of the install script; run that of {RELEASES}/latest"
        )));
    }
    let used = script_root().and_then(|used| used.canonicalize().ok());
    if used.map(without_prefix).as_deref() != Some(root) {
        let variable = if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "XDG_DATA_HOME or HOME"
        };
        return Err(wrong(&format!(
            "the install script would now use another folder, as {variable} was different when it installed this copy"
        )));
    }
    NamedTempFile::new_in(root).map_err(|error| wrong(&format!("cannot write there: {error}")))?;
    Ok(())
}

/// Where the script installs, by the same rules.
fn script_root() -> Option<PathBuf> {
    let data = if cfg!(windows) {
        folder_in("LOCALAPPDATA")?.join("Programs")
    } else {
        folder_in("XDG_DATA_HOME").or_else(|| Some(home_folder()?.join(".local/share")))?
    };
    Some(data.join("md-export"))
}

/// The version that a release's checksums are of.
fn newest(sums: &str) -> Result<Version, String> {
    let mut versions = entries(sums).filter_map(|(_, file)| {
        file.strip_prefix("md-export-")?
            .strip_suffix("-schemas.tar.gz")
    });
    let (Some(version), None) = (versions.next(), versions.next()) else {
        return Err("the latest release's SHA256SUMS does not say which version it is".into());
    };
    Version::parse(version)
        .map_err(|error| format!("the latest release has an invalid version, {version:?}: {error}"))
}

/// Each checksum, and the file it is of.
fn entries(sums: &str) -> impl Iterator<Item = (&str, &str)> {
    sums.lines().filter_map(|line| line.split_once("  "))
}

fn check_sum(data: &[u8], name: &str, sums: &str) -> Result<(), String> {
    let (expected, _) = entries(sums)
        .find(|(_, file)| *file == name)
        .ok_or_else(|| format!("the release's SHA256SUMS has no {name}"))?;
    if format!("{:x}", Sha256::digest(data)) != expected {
        return Err(format!("{name} has the wrong checksum, so it was not run"));
    }
    Ok(())
}

/// Where the releases are, and a private folder to work in.
struct Releases {
    address: String,
    scheme: &'static str,
    folder: TempDir,
}

impl Releases {
    fn find() -> Result<Self, String> {
        let address = env::var("MD_EXPORT_RELEASES").unwrap_or_default();
        let address = match address.trim_end_matches('/') {
            "" => RELEASES,
            address => address,
        };
        let scheme = ["https", "file"].into_iter().find(|scheme| {
            let rest = address.strip_prefix(scheme);
            rest.is_some_and(|rest| rest.starts_with("://"))
        });
        let folder = tempfile::tempdir();
        Ok(Self {
            address: address.into(),
            scheme: scheme.ok_or("MD_EXPORT_RELEASES must start with https:// or file://")?,
            folder: folder.map_err(|error| format!("temporary folder: {error}"))?,
        })
    }

    fn fetch(&self, path: &str) -> Result<Vec<u8>, String> {
        let url = format!("{}/{path}", self.address);
        // Not stdout, where a user's `.curlrc` may add to it.
        let file = self.folder.path().join("download");
        let mut command = downloader(&url, self.scheme, &file)?;
        debug!("running {command:?}");
        let output = self.start(&mut command).output();
        let output = output.map_err(|error| cannot_start(&command, &error))?;
        if output.status.success() {
            return fs::read(&file).map_err(|error| format!("{}: {error}", shown(&file)));
        }
        let log = String::from_utf8_lossy(&output.stderr);
        let mut cause = plain(log.trim());
        if cause.is_empty() {
            cause = output.status.to_string();
        }
        Err(format!("cannot download {}: {cause}", plain(&url)))
    }

    fn install(&self, script: &[u8], version: &Version) -> Result<(), String> {
        let path = self.folder.path().join(SCRIPT);
        fs::write(&path, script).map_err(|error| format!("{}: {error}", shown(&path)))?;
        let mut command = if cfg!(windows) {
            let mut command = Command::new(system32(r"WindowsPowerShell\v1.0\powershell.exe")?);
            command
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                // That of a newer PowerShell, if md-export was run from one, has modules this one cannot load.
                .env_remove("PSModulePath");
            command
        } else {
            Command::new("/bin/sh")
        };
        command
            .arg(&path)
            .env("MD_EXPORT_VERSION", version.to_string());
        debug!("running {command:?}");
        let status = self.start(&mut command).status();
        let status = status.map_err(|error| cannot_start(&command, &error))?;
        if !status.success() {
            return Err(format!(
                "could not update to {version}: the install script failed ({status})"
            ));
        }
        Ok(())
    }

    /// Not in the current directory, whose programs must not be found even if `PATH` has `.`.
    fn start<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command.current_dir(self.folder.path()).stdin(Stdio::null())
    }
}

fn cannot_start(command: &Command, error: &std::io::Error) -> String {
    let program = shown(command.get_program().as_ref());
    format!("cannot start {program}: {error}")
}

/// What downloads `url` to `file`, following redirects to HTTPS only.
fn downloader(url: &str, scheme: &str, file: &Path) -> Result<Command, String> {
    let curl = if cfg!(windows) {
        Some(system32("curl.exe")?)
    } else {
        on_path("curl")
    };
    if let Some(curl) = curl {
        let mut command = Command::new(curl);
        command
            .args(["--fail", "--silent", "--show-error", "--location"])
            .args(["--proto", &format!("={scheme}"), "--proto-redir", "=https"])
            .args(["--connect-timeout", "30", "--max-time", "120"])
            .args(["--globoff", "--url", url, "--output"])
            .arg(file);
        return Ok(command);
    }
    let wget = on_path("wget").ok_or("needs curl or GNU wget, and neither is on PATH")?;
    let mut command = Command::new(wget);
    command
        .args(["--no-verbose", "--timeout=30", "--tries=2", "-O"])
        .arg(file)
        .args(["--", url])
        // It cannot refuse redirects to HTTP, so they go to a proxy that is not there.
        // BusyBox's sends HTTPS there too, and so fails: it does not check certificates.
        .env("http_proxy", "http://127.0.0.1:1")
        .env("ftp_proxy", "http://127.0.0.1:1")
        .env("no_proxy", "");
    Ok(command)
}

/// Relative folders are left out, as they depend on the current one.
fn on_path(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(program))
        .find(|path| is_program(path))
}

#[cfg(unix)]
fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
    path.is_file()
}

fn system32(program: &str) -> Result<PathBuf, String> {
    let windows = folder_in("SystemRoot").ok_or("SystemRoot is not set")?;
    Ok(windows.join("System32").join(program))
}
