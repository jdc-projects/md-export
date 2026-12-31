//! `md-export upgrade`, with made-up releases, whose program is this one again or does not work.

use std::{
    env,
    error::Error,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::Command,
};

use flate2::{Compression, write::GzEncoder};
use md_export_tests::{checksum, described, place_program};
use tempfile::TempDir;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const NEWER: &str = "999.0.0";
const PROGRAM: &str = if cfg!(windows) {
    "md-export.exe"
} else {
    "md-export"
};
const ENDING: &str = if cfg!(windows) {
    "pc-windows-msvc.zip"
} else if cfg!(target_os = "macos") {
    "apple-darwin.tar.gz"
} else {
    "unknown-linux-gnu.tar.gz"
};
const BROKEN: &[u8] = b"#!/bin/sh\nexit 7\n";

/// A home with one md-export in it, and releases to upgrade it from.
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
        place_program(binary.as_ref(), &program)?;
        let computer = Self { home, folder };
        computer.add_decoys()?;
        computer.release(NEWER, BROKEN)?;
        Ok(computer)
    }

    /// As the install script would leave it.
    fn with_script_install() -> Result<Self> {
        let computer = Self::with(script_root().join(CURRENT))?;
        fs::write(computer.root().join("installed-by-script"), "1\n")?;
        lead(&computer.way(), &computer.folder)?;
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

    fn release(&self, version: &str, program: &[u8]) -> Result {
        let name = archive_name(version);
        let folder = name.trim_end_matches(".zip").trim_end_matches(".tar.gz");
        let archive = packed(&format!("{folder}/{PROGRAM}"), program)?;
        let sum = checksum(&archive);
        let sums = format!("{sum}  {name}\n{sum}  md-export-{version}-schemas.tar.gz\n");
        self.publish("latest/download/SHA256SUMS", sums.as_bytes())?;
        self.publish(&format!("download/v{version}/{name}"), &archive)
    }

    /// One that works, though it says that it has the version of this one.
    fn good_release(&self, version: &str) -> Result {
        self.release(version, &fs::read(self.folder.join(PROGRAM))?)
    }

    fn publish(&self, path: &str, data: &[u8]) -> Result {
        let path = self.home.path().join("releases").join(path);
        fs::create_dir_all(path.parent().ok_or("a file needs a name")?)?;
        Ok(fs::write(path, data)?)
    }

    /// What is on the user's `PATH`.
    fn way(&self) -> PathBuf {
        if cfg!(windows) {
            self.root().join("current")
        } else {
            self.home.path().join(".local/bin/md-export")
        }
    }

    /// Upgrades, with nothing but md-export to be found, and checks that this version and nothing else is left.
    fn upgrades_to(&self, version: &str) -> Result {
        let mut command = self.command(&["upgrade"]);
        command.env("PATH", "");
        let said = format!(
            "Upgrading md-export from {CURRENT} to {version}\nUpgraded md-export to {version}\n"
        );
        succeeds(&mut command, &said)?;
        let folder = self.root().join(version).canonicalize()?;
        assert!(self.way().canonicalize()?.starts_with(folder));
        let mut left = vec![version, "installed-by-script"];
        if cfg!(windows) {
            left.extend([CURRENT, "current"]); // the old one was running
        }
        left.sort_unstable();
        let mut names = vec![];
        for entry in fs::read_dir(self.root())? {
            names.push(
                entry?
                    .file_name()
                    .into_string()
                    .map_err(|_| "an odd name")?,
            );
        }
        names.sort();
        assert_eq!(names, left);
        Ok(())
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
            .env("MD_EXPORT_RELEASES", self.releases())
            .env("MD_EXPORT_VERSION", "0.0.1"); // the user's own must not choose another
        command
    }

    fn succeeds(&self, args: &[&str], stdout: &str) -> Result {
        succeeds(&mut self.command(args), stdout)
    }

    /// Fails with this message, changing nothing, and still works.
    fn refuses(&self, message: &str) -> Result {
        self.refuses_with(&mut self.command(&["upgrade"]), message)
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

fn archive_name(version: &str) -> String {
    format!("md-export-{version}-{}-{ENDING}", env::consts::ARCH)
}

fn packed(name: &str, data: &[u8]) -> Result<Vec<u8>> {
    if cfg!(windows) {
        let mut archive = ZipWriter::new(Cursor::new(vec![]));
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        archive.start_file(name, options)?;
        archive.write_all(data)?;
        return Ok(archive.finish()?.into_inner());
    }
    let mut archive = tar::Builder::new(GzEncoder::new(vec![], Compression::none()));
    let mut header = tar::Header::new_gnu();
    header.set_size(data.len() as u64);
    header.set_mode(0o755);
    archive.append_data(&mut header, name, data)?;
    Ok(archive.into_inner()?.finish()?)
}

/// Makes the way to a version, as the install script does.
fn lead(way: &Path, folder: &Path) -> Result {
    fs::create_dir_all(way.parent().ok_or("a file needs a place")?)?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(folder.join(PROGRAM), way)?;
    #[cfg(windows)]
    {
        // `mklink` takes a forward slash for an option.
        let [from, to] = [way, folder].map(|path| path.components().collect::<PathBuf>());
        let mut command = Command::new("cmd");
        command.args(["/c", "mklink", "/J"]);
        let made = command.arg(from).arg(to).output()?;
        assert!(made.status.success(), "{}", described(&made));
    }
    Ok(())
}

#[test]
fn a_script_install_upgrades() -> Result {
    let computer = Computer::with_script_install()?;
    computer.succeeds(
        &["upgrade", "--check"],
        &format!("md-export {NEWER} is available, and this is {CURRENT}; to upgrade, run `md-export upgrade`\n"),
    )?;
    assert!(!computer.root().join(NEWER).exists());
    computer.good_release(NEWER)?;
    // What a run that was cut short may leave.
    for folder in [".new/files", NEWER] {
        fs::create_dir_all(computer.root().join(folder))?;
        fs::write(computer.root().join(folder).join(PROGRAM), "half of it")?;
    }
    computer.upgrades_to(NEWER)
}

#[test]
fn it_upgrades_when_started_by_the_way_to_it() -> Result {
    let computer = Computer::with_script_install()?;
    computer.good_release(NEWER)?;
    let way = computer.way();
    let program = if cfg!(windows) {
        way.join(PROGRAM)
    } else {
        way
    };
    let mut command = Command::new(program);
    for (name, value) in computer.command(&[]).get_envs() {
        command.env(name, value.unwrap_or_default());
    }
    let output = command.arg("upgrade").output()?;
    assert!(output.status.success(), "{}", described(&output));
    assert!(computer.root().join(NEWER).join(PROGRAM).is_file());
    Ok(())
}

#[test]
fn a_new_version_that_does_not_work_is_not_kept() -> Result {
    let computer = Computer::with_script_install()?;
    let message = "the new md-export did not work here, so nothing was installed: ";
    computer.refuses(message)?;
    // Nor is one of the same version lost.
    fs::create_dir(computer.root().join(NEWER))?;
    fs::write(computer.root().join(NEWER).join(PROGRAM), "")?;
    computer.refuses(message)
}

#[test]
fn the_archive_must_be_the_releases_own() -> Result {
    let computer = Computer::with_script_install()?;
    let name = archive_name(NEWER);
    computer.publish(&format!("download/v{NEWER}/{name}"), b"another")?;
    computer.refuses(&format!(
        "the checksum of {name} is wrong, so nothing was installed"
    ))?;
    let sums = format!("0  md-export-{NEWER}-schemas.tar.gz\n");
    computer.publish("latest/download/SHA256SUMS", sums.as_bytes())?;
    computer.refuses(&format!("the latest release has no {name}"))
}

#[test]
fn another_way_to_md_export_is_left_alone() -> Result {
    let computer = Computer::with_script_install()?;
    let other = computer.home.path().join("other");
    fs::create_dir(&other)?;
    fs::write(other.join(PROGRAM), "")?;
    if cfg!(windows) {
        fs::remove_dir(computer.way())?;
    } else {
        fs::remove_file(computer.way())?;
    }
    lead(&computer.way(), &other)?;
    computer.refuses("does not lead to")
}

#[cfg(unix)]
#[test]
fn only_one_runs_at_a_time_and_leaves_nothing_when_stopped() -> Result {
    let computer = Computer::with_script_install()?;
    let lock = computer.root().join(".lock");
    fs::write(&lock, "")?;
    computer.refuses("another install is running")?;
    fs::remove_file(&lock)?;

    // Reading this waits for good.
    let archive = format!("releases/download/v{NEWER}/{}", archive_name(NEWER));
    let archive = computer.home.path().join(archive);
    fs::remove_file(&archive)?;
    assert!(Command::new("mkfifo").arg(&archive).status()?.success());
    let before = files(&computer.root())?;
    assert_eq!(stop(&computer, ".new")?.code(), Some(128 + 15)); // as a shell says that it was asked to end
    assert_eq!(files(&computer.root())?, before);
    fs::remove_file(&archive)?;

    // While the new version makes the switch.
    computer.release(NEWER, b"#!/bin/sh\nkill -TERM $PPID; sleep 1; exit 7\n")?;
    let before = files(&computer.root())?;
    assert!(!computer.command(&["upgrade"]).status()?.success());
    assert_eq!(files(&computer.root())?, before);

    // While it unpacks. It may be done before it notices, but does all of it or nothing.
    computer.good_release(NEWER)?;
    let size = fs::metadata(computer.folder.join(PROGRAM))?.len();
    stop(&computer, ".new/files")?;
    if files(&computer.root())? != before {
        let program = computer.root().join(NEWER).join(PROGRAM);
        assert_eq!(computer.way().canonicalize()?, program.canonicalize()?);
        assert_eq!(fs::metadata(program)?.len(), size);
        assert_eq!(fs::read_dir(computer.root())?.count(), 2);
    }
    Ok(())
}

/// Asks an upgrade to stop once this is there.
#[cfg(unix)]
fn stop(computer: &Computer, once: &str) -> Result<std::process::ExitStatus> {
    let mut running = computer.command(&["upgrade"]).spawn()?;
    while !computer.root().join(once).exists() {
        if let Some(status) = running.try_wait()? {
            return Ok(status);
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let id = running.id().to_string();
    Command::new("kill").args(["-TERM", &id]).status()?;
    Ok(running.wait()?)
}

#[cfg(unix)]
#[test]
fn only_the_user_may_change_what_it_installs() -> Result {
    use std::os::unix::fs::PermissionsExt;
    let computer = Computer::with_script_install()?;
    computer.good_release(NEWER)?;
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "umask 000; exec \"$0\" upgrade"]);
    command.arg(computer.folder.join(PROGRAM));
    for (name, value) in computer.command(&[]).get_envs() {
        command.env(name, value.unwrap_or_default());
    }
    let output = command.output()?;
    assert!(output.status.success(), "{}", described(&output));
    let folder = computer.root().join(NEWER);
    for path in [folder.join(PROGRAM), folder] {
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o755);
    }
    Ok(())
}

#[test]
fn other_installs_are_left_alone() -> Result {
    let scoop = "run `scoop update`, then `scoop update md-export`";
    for (folder, how) in [
        (
            "Cellar/md-export/1.0.0/libexec",
            "run `brew update`, then `brew upgrade md-export`",
        ),
        ("scoop-install.json/apps/md-export/1.0.0", scoop),
        ("install.json/apps/md-export/1.0.0", scoop),
        (
            "packages/apt",
            "run `sudo apt update`, then `sudo apt install md-export`",
        ),
        ("packages/dnf", "run `sudo dnf upgrade --refresh md-export`"),
        (
            "packages/image",
            "pull a newer ghcr.io/jdc-projects/md-export-cli",
        ),
        // Not Scoop's, as its own file is not there.
        (
            "apps/md-export/1.0.0",
            "see https://github.com/jdc-projects/md-export/releases/latest",
        ),
        (
            "unpacked/md-export-1.0.0",
            "see https://github.com/jdc-projects/md-export/releases/latest",
        ),
    ] {
        let computer = Computer::with(folder)?;
        if let Some((mark, _)) = folder.split_once("/apps/") {
            fs::write(computer.folder.join(mark), "{}")?;
        }
        if let Some(system) = folder.strip_prefix("packages/") {
            fs::write(
                computer.folder.join("installed-by-package"),
                format!("{system}\n"),
            )?;
        }
        let is_newer =
            format!("md-export {NEWER} is available, and this is {CURRENT}; to upgrade, {how}\n");
        computer.succeeds(&["upgrade", "--check"], &is_newer)?;
        computer.refuses(&format!(
            "only a copy that the install script installed can upgrade itself; for md-export {NEWER}, {how}"
        ))?;
        computer.release(CURRENT, BROKEN)?;
        computer.succeeds(
            &["upgrade"],
            &format!("md-export {CURRENT} is up to date\n"),
        )?;
    }
    Ok(())
}

#[test]
fn versions_are_compared_as_semantic_versions() -> Result {
    let computer = Computer::with_script_install()?;
    let is_current = format!("md-export {CURRENT} is up to date\n");
    for version in [CURRENT, &format!("{CURRENT}+build"), "0.0.1", "0.0.1-rc.1"] {
        computer.release(version, BROKEN)?;
        computer.succeeds(&["upgrade", "--check"], &is_current)?;
        computer.succeeds(&["upgrade"], &is_current)?;
    }
    computer.good_release("999.0.0-rc.1")?;
    computer.upgrades_to("999.0.0-rc.1")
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
        computer.publish("latest/download/SHA256SUMS", sums.as_bytes())?;
        computer.refuses("the latest release has an invalid version")?;
    }
    let two = "0  md-export-999.0.0-schemas.tar.gz\n0  md-export-998.0.0-schemas.tar.gz\n";
    for sums in ["", "<html>", two] {
        computer.publish("latest/download/SHA256SUMS", sums.as_bytes())?;
        computer.refuses("SHA256SUMS does not say which version it is")?;
    }
    Ok(())
}

#[test]
fn without_a_network_nothing_changes() -> Result {
    let computer = Computer::with_script_install()?;
    let mut command = computer.command(&["upgrade"]);
    // Nothing listens there.
    command.env("MD_EXPORT_RELEASES", "https://127.0.0.1:1/releases/");
    computer.refuses_with(
        &mut command,
        "cannot download https://127.0.0.1:1/releases/latest/download/SHA256SUMS: ",
    )?;
    fs::remove_dir_all(computer.home.path().join("releases/download"))?;
    computer.refuses(&format!("download/v{NEWER}/{}: ", archive_name(NEWER)))?;
    let mut command = computer.command(&["upgrade"]);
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
fn another_layout_is_left_alone() -> Result {
    let computer = Computer::with_script_install()?;
    fs::write(computer.root().join("installed-by-script"), "2\n")?;
    computer.refuses("laid out by another version of the install script")
}

#[test]
fn update_no_longer_means_md_export_itself() -> Result {
    let computer = Computer::with_script_install()?;
    computer.release(NEWER, BROKEN)?;
    // The config here is broken, and it still says so first.
    for (args, hint) in [
        (&["update"][..], "run `md-export upgrade`\n"),
        (&["update", "--check"], "run `md-export upgrade --check`\n"),
    ] {
        let output = computer.command(args).output()?;
        let said = [output.stdout.as_slice(), &output.stderr].concat();
        let is_said = String::from_utf8_lossy(&said).contains(hint);
        assert!(
            is_said && output.status.code() == Some(2),
            "{}",
            described(&output)
        );
    }
    assert!(!computer.root().join(NEWER).exists());
    Ok(())
}
