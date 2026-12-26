//! `md-export update`, with made-up releases and a small script in place of the real one.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NEWER: &str = "999.0.0";
const PROGRAM: &str = if cfg!(windows) {
    "md-export.exe"
} else {
    "md-export"
};
const SCRIPT: &str = if cfg!(windows) {
    "install.ps1"
} else {
    "install.sh"
};

/// Makes the folder of the new version, with a file that says what the script was given.
const INSTALLS: &str = if cfg!(windows) {
    r#"$ErrorActionPreference = "Stop"
$to = "$env:TEST_ROOT\$env:MD_EXPORT_VERSION"
New-Item -ItemType Directory $to | Out-Null
Set-Content "$to\ran" "$env:MD_EXPORT_RELEASES", $PSScriptRoot
"#
} else {
    r#"set -e
mkdir "$TEST_ROOT/$MD_EXPORT_VERSION"
printf '%s\n' "$MD_EXPORT_RELEASES" "$(dirname "$0")" > "$TEST_ROOT/$MD_EXPORT_VERSION/ran"
"#
};

const FAILS: &str = if cfg!(windows) {
    "[Console]::Error.WriteLine('the disk is full'); exit 7"
} else {
    "echo 'the disk is full' >&2; exit 7"
};

/// A home with one md-export in it, and releases to update it from.
struct Computer {
    home: TempDir,
    folder: PathBuf,
}

impl Computer {
    /// Puts md-export in `folder`, below the home.
    fn with(folder: impl AsRef<Path>) -> Result<Self> {
        let binary =
            env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
        // On the disk that has the program, so that it can be linked.
        let home = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
        let folder = home.path().join(folder);
        fs::create_dir_all(&folder)?;
        let program = folder.join(PROGRAM);
        fs::hard_link(&binary, &program).or_else(|_| fs::copy(&binary, &program).map(drop))?;
        let computer = Self { home, folder };
        computer.add_decoys()?;
        computer.release(NEWER, INSTALLS)?;
        Ok(computer)
    }

    /// As the install script would leave it.
    fn with_script_install() -> Result<Self> {
        let computer = Self::with(script_root().join(CURRENT))?;
        fs::write(computer.root().join("installed-by-script"), "1\n")?;
        Ok(computer)
    }

    /// Programs and a config in the current directory, none of which may be used.
    fn add_decoys(&self) -> Result {
        let here = self.home.path().join("here");
        fs::create_dir(&here)?;
        fs::write(here.join("md-export.yaml"), "not: a config")?;
        for name in ["curl", "wget", "sh", "curl.exe", "powershell.exe"] {
            let path = here.join(name);
            fs::write(&path, "#!/bin/sh\necho decoy >&2\nexit 9\n")?;
            #[cfg(unix)]
            set_mode(&path, 0o755)?;
        }
        Ok(())
    }

    fn root(&self) -> PathBuf {
        self.home.path().join(script_root())
    }

    fn release(&self, version: &str, script: &str) -> Result {
        let sum = format!("{:x}", Sha256::digest(script));
        let sums = format!("{sum}  {SCRIPT}\n{sum}  md-export-{version}-schemas.tar.gz\n");
        self.publish("latest/download/SHA256SUMS", &sums)?;
        self.publish(&format!("download/v{version}/{SCRIPT}"), script)
    }

    fn publish(&self, path: &str, text: &str) -> Result {
        let path = self.home.path().join("releases").join(path);
        fs::create_dir_all(path.parent().ok_or("a file needs a name")?)?;
        Ok(fs::write(path, text)?)
    }

    fn releases(&self) -> String {
        let path = self.home.path().join("releases").display().to_string();
        let path = path.replace('\\', "/");
        format!("file:///{}", path.trim_start_matches('/'))
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut path = vec![PathBuf::from("."), PathBuf::new()];
        path.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
        let mut command = Command::new(self.folder.join(PROGRAM));
        command
            .args(args)
            .current_dir(self.home.path().join("here"))
            .env("HOME", self.home.path())
            .env("XDG_DATA_HOME", self.home.path().join("data"))
            .env("LOCALAPPDATA", self.home.path().join("data"))
            .env("PATH", env::join_paths(path).unwrap_or_default())
            .env("TEST_ROOT", self.root())
            .env("MD_EXPORT_RELEASES", self.releases())
            .env("MD_EXPORT_VERSION", "0.0.1"); // the user's own must not choose another
        command
    }

    fn succeeds(&self, args: &[&str], stdout: &str) -> Result {
        succeeds(&mut self.command(args), stdout)
    }

    /// Fails with this message, changing nothing, and still works.
    fn refuses(&self, message: &str) -> Result {
        self.refuses_with(&mut self.command(&["update"]), message)
    }

    fn refuses_with(&self, command: &mut Command, message: &str) -> Result {
        // Not all of the home, where PowerShell keeps files of its own.
        let around = self.folder.parent().ok_or("a folder needs a place")?;
        let before = files(around)?;
        let output = command.output()?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        if output.status.code() != Some(1) || !stderr.contains(message) {
            return Err(format!("not {message:?}: {}", described(&output)).into());
        }
        assert!(output.stdout.is_empty(), "{}", described(&output));
        assert_eq!(files(around)?, before);
        self.succeeds(&["--version"], &format!("md-export {CURRENT}\n"))
    }
}

fn script_root() -> PathBuf {
    let programs = if cfg!(windows) { "Programs" } else { "" };
    Path::new("data").join(programs).join("md-export")
}

fn succeeds(command: &mut Command, stdout: &str) -> Result {
    let output = command.output()?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout) != stdout {
        return Err(format!("not {stdout:?}: {}", described(&output)).into());
    }
    Ok(())
}

fn described(output: &Output) -> String {
    let [stdout, stderr] =
        [&output.stdout, &output.stderr].map(|text| String::from_utf8_lossy(text));
    format!("{}\nstdout: {stdout}\nstderr: {stderr}", output.status)
}

/// Every path in a folder, in order.
fn files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut found = vec![];
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        found.push(entry.path());
        if entry.file_type()?.is_dir() {
            found.extend(files(&entry.path())?);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result {
    use std::os::unix::fs::PermissionsExt;
    Ok(fs::set_permissions(path, fs::Permissions::from_mode(mode))?)
}

/// The way to it that the install script makes.
fn link(computer: &Computer) -> Result<PathBuf> {
    #[cfg(unix)]
    {
        let link = computer.home.path().join("md-export");
        std::os::unix::fs::symlink(computer.folder.join(PROGRAM), &link)?;
        Ok(link)
    }
    #[cfg(windows)]
    {
        let link = computer.root().join("current");
        // `mklink` takes a forward slash for an option.
        let [from, to] =
            [&link, &computer.folder].map(|path| path.components().collect::<PathBuf>());
        let mut command = Command::new("cmd");
        command.args(["/c", "mklink", "/J"]);
        let made = command.arg(from).arg(to).output()?;
        assert!(made.status.success(), "{}", described(&made));
        Ok(link.join(PROGRAM))
    }
}

#[test]
fn a_script_install_updates() -> Result {
    let computer = Computer::with_script_install()?;
    computer.succeeds(
        &["update", "--check"],
        &format!("md-export {NEWER} is available, and this is {CURRENT}; to update, run `md-export update`\n"),
    )?;
    assert!(!computer.root().join(NEWER).exists());

    let mut command = Command::new(link(&computer)?);
    let like = computer.command(&[]);
    for (name, value) in like.get_envs() {
        command.env(name, value.unwrap_or_default());
    }
    command
        .arg("update")
        .current_dir(computer.home.path().join("here"));
    succeeds(
        &mut command,
        &format!("Updated md-export from {CURRENT} to {NEWER}\n"),
    )?;
    let ran = fs::read_to_string(computer.root().join(NEWER).join("ran"))?;
    let (releases, folder) = ran.split_once('\n').ok_or("the script wrote too little")?;
    assert_eq!(releases.trim(), computer.releases());
    assert!(!Path::new(folder.trim()).exists(), "{folder} is left");
    Ok(())
}

#[test]
fn other_installs_are_left_alone() -> Result {
    let winget = "winget upgrade --id jdc-projects.md-export --exact";
    let package =
        "Microsoft/WinGet/Packages/jdc-projects.md-export_Microsoft.Winget.Source_8wekyb3d8bbwe";
    for (folder, how) in [
        (
            "Cellar/md-export/1.0.0/libexec",
            "run `brew upgrade md-export`",
        ),
        (package, &format!("run `{winget}`")),
        (
            &format!("{package}/md-export-1.0.0"),
            &format!("run `{winget}`"),
        ),
        (
            "unpacked/md-export-1.0.0",
            "see https://github.com/jdc-projects/md-export/releases/latest",
        ),
    ] {
        let computer = Computer::with(folder)?;
        let is_newer =
            format!("md-export {NEWER} is available, and this is {CURRENT}; to update, {how}\n");
        computer.succeeds(&["update", "--check"], &is_newer)?;
        computer.refuses(&format!(
            "only a copy that the install script installed can update itself; for md-export {NEWER}, {how}"
        ))?;
        computer.release(CURRENT, INSTALLS)?;
        computer.succeeds(&["update"], &format!("md-export {CURRENT} is up to date\n"))?;
    }
    Ok(())
}

#[test]
fn versions_are_compared_as_semantic_versions() -> Result {
    let computer = Computer::with_script_install()?;
    let is_current = format!("md-export {CURRENT} is up to date\n");
    for version in [CURRENT, &format!("{CURRENT}+build"), "0.0.1", "0.0.1-rc.1"] {
        computer.release(version, INSTALLS)?;
        computer.succeeds(&["update", "--check"], &is_current)?;
        computer.succeeds(&["update"], &is_current)?;
    }
    computer.release("999.0.0-rc.1", INSTALLS)?;
    computer.succeeds(
        &["update"],
        &format!("Updated md-export from {CURRENT} to 999.0.0-rc.1\n"),
    )
}

#[test]
fn an_odd_version_is_refused() -> Result {
    let computer = Computer::with_script_install()?;
    for version in [
        "../../evil",
        "1.0",
        "v999.0.0",
        "999.0.0/..",
        "999.0.0;id",
        "",
    ] {
        let sums = format!("0  md-export-{version}-schemas.tar.gz\n");
        computer.publish("latest/download/SHA256SUMS", &sums)?;
        computer.refuses("the latest release has an invalid version")?;
    }
    let two = "0  md-export-999.0.0-schemas.tar.gz\n0  md-export-998.0.0-schemas.tar.gz\n";
    for sums in ["", "<html>", two] {
        computer.publish("latest/download/SHA256SUMS", sums)?;
        computer.refuses("SHA256SUMS does not say which version it is")?;
    }
    Ok(())
}

#[test]
fn a_script_that_is_not_the_releases_own_never_runs() -> Result {
    let computer = Computer::with_script_install()?;
    computer.publish(
        &format!("download/v{NEWER}/{SCRIPT}"),
        &format!("{INSTALLS}\n"),
    )?;
    computer.refuses(&format!(
        "{SCRIPT} has the wrong checksum, so it was not run"
    ))?;
    let sums = format!("0  md-export-{NEWER}-schemas.tar.gz\n");
    computer.publish("latest/download/SHA256SUMS", &sums)?;
    computer.refuses(&format!("the release's SHA256SUMS has no {SCRIPT}"))
}

#[test]
fn a_failure_of_the_script_is_passed_on() -> Result {
    let computer = Computer::with_script_install()?;
    computer.release(NEWER, FAILS)?;
    computer.refuses("the disk is full")?;
    computer.refuses(&format!(
        "could not update to {NEWER}: the install script failed (exit "
    ))
}

#[test]
fn without_a_network_nothing_changes() -> Result {
    let computer = Computer::with_script_install()?;
    let mut command = computer.command(&["update"]);
    // Nothing listens there.
    command.env("MD_EXPORT_RELEASES", "https://127.0.0.1:1/releases/");
    computer.refuses_with(
        &mut command,
        "cannot download https://127.0.0.1:1/releases/latest/download/SHA256SUMS: ",
    )?;
    fs::remove_dir_all(computer.home.path().join("releases/download"))?;
    computer.refuses(&format!("download/v{NEWER}/{SCRIPT}: curl: (37)"))?;
    let mut command = computer.command(&["update"]);
    command.env("MD_EXPORT_RELEASES", "http://127.0.0.1:1/releases");
    computer.refuses_with(&mut command, "must start with https:// or file://")
}

#[test]
fn a_folder_that_cannot_be_written_to_is_left_alone() -> Result {
    let computer = Computer::with_script_install()?;
    let root = computer.root();
    #[cfg(unix)]
    set_mode(&root, 0o555)?;
    #[cfg(windows)]
    let icacls = |change: [&str; 2]| -> Result {
        let changed = Command::new("icacls").arg(&root).args(change).output()?;
        assert!(changed.status.success(), "{}", described(&changed));
        Ok(())
    };
    #[cfg(windows)]
    icacls(["/deny", "*S-1-1-0:(WD,AD)"])?; // everyone, adding files and folders

    // Nothing stops the administrator of a Linux container.
    let result = if fs::write(root.join("test"), "").is_ok() && cfg!(unix) {
        Ok(())
    } else {
        computer.refuses("cannot write there: ")
    };
    #[cfg(unix)]
    set_mode(&root, 0o755)?;
    #[cfg(windows)]
    icacls(["/remove:d", "*S-1-1-0"])?;
    result
}

#[test]
fn a_folder_the_script_would_not_use_is_left_alone() -> Result {
    let computer = Computer::with_script_install()?;
    let other = computer.home.path().join("other");
    let mut command = computer.command(&["update"]);
    command
        .env("XDG_DATA_HOME", &other)
        .env("LOCALAPPDATA", &other);
    computer.refuses_with(
        &mut command,
        "the install script would now use another folder",
    )?;
    fs::write(computer.root().join("installed-by-script"), "2\n")?;
    computer.refuses("laid out by another version of the install script")
}

#[test]
fn the_users_curl_settings_do_no_harm() -> Result {
    let computer = Computer::with_script_install()?;
    let settings = "-w \"\\n\"\nremote-name-all\n";
    fs::write(computer.home.path().join(".curlrc"), settings)?;
    let mut command = computer.command(&["update"]);
    // It looks in these first.
    command
        .env_remove("CURL_HOME")
        .env_remove("XDG_CONFIG_HOME");
    succeeds(
        &mut command,
        &format!("Updated md-export from {CURRENT} to {NEWER}\n"),
    )
}

/// A redirect needs a server with a certificate, so these check only that each program is told to refuse one to HTTP.
#[cfg(unix)]
mod stand_ins {
    use super::*;

    const CURL: &str = r#"#!/bin/sh
case " $* " in
  *" --proto =file --proto-redir =https "*) ;;
  *) echo "follows any redirect: $*" >&2; exit 2 ;;
esac
while [ $# -gt 0 ]; do
  case $1 in
    --url) from=${2#file://} ;;
    --output) to=$2 ;;
  esac
  shift
done
/bin/cp "$from" "$to"
"#;

    const WGET: &str = r#"#!/bin/sh
nowhere=http://127.0.0.1:1
if [ "$http_proxy $ftp_proxy ${no_proxy-unset}" != "$nowhere $nowhere " ]; then
  echo "follows any redirect" >&2
  exit 2
fi
while [ $# -gt 0 ]; do
  case $1 in
    --no-verbose | --timeout=* | --tries=* | --) ;;
    -O) to=$2; shift ;;
    file://*) from=${1#file://} ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done
/bin/cp "$from" "$to"
"#;

    /// Runs `md-export update --check` with only what is in `programs`, and the decoys, on `PATH`.
    fn check(computer: &Computer, programs: &Path) -> Result<Command> {
        let mut command = computer.command(&["update", "--check"]);
        command
            .env(
                "PATH",
                env::join_paths([Path::new("."), Path::new(""), programs])?,
            )
            .env("no_proxy", "*");
        Ok(command)
    }

    #[test]
    fn redirects_must_be_to_https() -> Result {
        let is_newer = format!(
            "md-export {NEWER} is available, and this is {CURRENT}; to update, run `md-export update`\n"
        );
        for (name, script) in [("curl", CURL), ("wget", WGET)] {
            let computer = Computer::with_script_install()?;
            let programs = computer.home.path().join("programs");
            fs::create_dir(&programs)?;
            // Passed over, as nobody can run it.
            fs::write(programs.join("curl"), "")?;
            computer.refuses_with(
                &mut check(&computer, &programs)?,
                "needs curl or GNU wget, and neither is on PATH",
            )?;
            fs::write(programs.join(name), script)?;
            set_mode(&programs.join(name), 0o755)?;
            succeeds(&mut check(&computer, &programs)?, &is_newer)?;
        }
        Ok(())
    }
}
