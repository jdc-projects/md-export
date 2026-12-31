//! Upgrades a copy that the install script installed. The old copy gets the new one, which then switches to itself, so that
//! a version decides how it is laid out.

mod layout;
pub(crate) mod newer;

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

use layout::{PROGRAM, Work};
use md_export_install::{fetch, unpack};

use semver::Version;
use tempfile::NamedTempFile;

use crate::{
    Failure,
    config::{program_folder, shown},
    plugins::{plain, print},
};

const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
/// That of the newest release, below the address of all of them.
const SUMS: &str = "latest/download/SHA256SUMS";
/// The install script leaves it above the folder of each version.
const MARK: &str = "installed-by-script";
/// The version of the script's layout, which the mark holds.
const LAYOUT: &str = "1";
/// How the archives of this system end.
const ENDING: &str = if cfg!(windows) {
    "pc-windows-msvc.zip"
} else if cfg!(target_os = "macos") {
    "apple-darwin.tar.gz"
} else {
    "unknown-linux-gnu.tar.gz"
};

pub(crate) fn run(is_check: bool) -> Result<(), Failure> {
    upgrade(is_check).map_err(Failure::Document)
}

/// What an older copy asks of a new one that it has put in place: a failure must have changed nothing.
pub(crate) fn finish() -> Result<(), Failure> {
    let folder = program_folder().map_err(|error| Failure::Document(error.to_string()))?;
    let Install::Script(root) = Install::of(&folder) else {
        return Err(Failure::Usage("only for `md-export upgrade` itself".into()));
    };
    layout::switch(&root, &folder).map_err(Failure::Document)?;
    layout::remove_others(&root, &folder);
    Ok(())
}

/// Whether this is the copy in our container image.
pub(crate) fn is_image() -> bool {
    program_folder().is_ok_and(|folder| matches!(Install::of(&folder), Install::Image))
}

fn say(text: &str) -> Result<(), String> {
    print(text).map_err(|failure| failure.message().into())
}

fn upgrade(is_check: bool) -> Result<(), String> {
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    let program = program_folder().map_err(|error| format!("installation: {error}"))?;
    let install = Install::of(&program);
    let releases = Releases::find()?;
    let sums = releases.get(SUMS)?;
    let sums = String::from_utf8_lossy(&sums);
    let newest = newest(&sums)?;
    if newest.cmp_precedence(&current).is_le() {
        return say(&format!("md-export {current} is up to date\n"));
    }
    if is_check {
        return say(&install.about(&newest, &current));
    }
    let how = install.how_to_upgrade();
    let Install::Script(root) = install else {
        return Err(format!(
            "only a copy that the install script installed can upgrade itself; for md-export {newest}, {how}"
        ));
    };
    check_root(&root)?;
    // As the install script does, so that nobody else can change the programs.
    #[cfg(unix)]
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o022));
    let work = Work::start(&root)?;
    say(&format!("Upgrading md-export from {current} to {newest}\n"))?;
    let name = format!("md-export-{newest}-{}-{ENDING}", env::consts::ARCH);
    let expected = sum_of(&name, &sums)?;
    let archive = releases.get(&format!("download/v{newest}/{name}"))?;
    if md_export_install::checksum(&archive) != expected {
        return Err(format!(
            "the checksum of {name} is wrong, so nothing was installed"
        ));
    }
    let unpacked = work.folder().join("files");
    work.whole(|| unpack(&name, &archive, unpacked.clone()))?;
    let folder = name.trim_end_matches(".zip").trim_end_matches(".tar.gz");
    let new = unpacked.join(folder);
    work.whole(|| put_in_place(&new, &root.join(newest.to_string()), &work))?;
    // Done, even if nobody reads this.
    let _ = say(&format!("Upgraded md-export to {newest}\n"));
    Ok(())
}

/// Puts the new version in its place, and has it do the rest. If it cannot, all is as before.
fn put_in_place(new: &Path, folder: &Path, work: &Work) -> Result<(), String> {
    let before = work.folder().join("before");
    let is_there = folder.exists(); // as after a run that was cut short
    if is_there {
        layout::rename(folder, &before)?;
    }
    layout::rename(new, folder)?;
    let program = folder.join(PROGRAM);
    let mut command = Command::new(&program);
    // The name that every version knows, those before 2.0 too.
    command.args(["update", "--finish"]);
    // Ctrl-C in the terminal must not stop it half way.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let status = command.status();
    let cause = match status {
        Ok(status) if status.success() => return Ok(()),
        Ok(status) => status.to_string(),
        Err(error) => error.to_string(),
    };
    layout::rename(folder, &work.folder().join("failed"))?;
    if is_there {
        layout::rename(&before, folder)?;
    }
    Err(format!(
        "the new md-export did not work here, so nothing was installed: {cause}"
    ))
}

/// How this copy came to be here, by the real path of its folder.
enum Install {
    /// By our script, in this folder.
    Script(PathBuf),
    /// By Homebrew, as this formula.
    Homebrew(String),
    /// By Scoop, as this app.
    Scoop(String),
    /// By our package for `apt` or `dnf`.
    Apt,
    Dnf,
    /// In our container image.
    Image,
    Other,
}

impl Install {
    fn of(program: &Path) -> Self {
        if let Some(root) = program.parent()
            && root.join(MARK).is_file()
        {
            return Self::Script(root.into());
        }
        // Only our packages have it.
        match fs::read_to_string(program.join("installed-by-package"))
            .as_deref()
            .map(str::trim)
        {
            Ok("apt") => return Self::Apt,
            Ok("dnf") => return Self::Dnf,
            Ok("image") => return Self::Image,
            _ => {}
        }
        let parts: Vec<_> = program.iter().map(|part| part.to_string_lossy()).collect();
        let parts: Vec<_> = parts.iter().map(AsRef::as_ref).collect();
        match parts[..] {
            [.., "Cellar", formula, _, "libexec"] => Self::Homebrew(plain(formula)),
            // People choose Scoop's own folder, but it leaves a file in each app's: the second one before Scoop 0.6.
            [.., "apps", app, _]
                if ["scoop-install.json", "install.json"]
                    .iter()
                    .any(|name| program.join(name).is_file()) =>
            {
                Self::Scoop(plain(app))
            }
            _ => Self::Other,
        }
    }

    /// That there is a newer version, and how to get it.
    fn about(&self, newest: &Version, current: &Version) -> String {
        let how = self.how_to_upgrade();
        format!("md-export {newest} is available, and this is {current}; to upgrade, {how}\n")
    }

    fn how_to_upgrade(&self) -> String {
        match self {
            Self::Script(_) => "run `md-export upgrade`".into(),
            Self::Homebrew(formula) => format!("run `brew update`, then `brew upgrade {formula}`"),
            Self::Scoop(app) => format!("run `scoop update`, then `scoop update {app}`"),
            Self::Apt => "run `sudo apt update`, then `sudo apt install md-export`".into(),
            Self::Dnf => "run `sudo dnf upgrade --refresh md-export`".into(),
            Self::Image => "pull a newer ghcr.io/jdc-projects/md-export-cli".into(),
            Self::Other => format!("see {RELEASES}/latest"),
        }
    }
}

/// Whether this can upgrade the copy in `root`, before downloading anything.
fn check_root(root: &Path) -> Result<(), String> {
    let wrong = |cause: &dyn std::fmt::Display| format!("{}: {cause}", shown(root));
    let layout = fs::read_to_string(root.join(MARK)).map_err(|error| wrong(&error))?;
    if layout.trim() != LAYOUT {
        return Err(wrong(&format!(
            "laid out by another version of the install script; run that of {RELEASES}/latest"
        )));
    }
    let file = NamedTempFile::new_in(root)
        .map_err(|error| wrong(&format!("cannot write there: {error}")))?;
    if !is_same_owner(root, file.path()) {
        return Err(wrong(
            &"belongs to another user; run this as that user, without sudo",
        ));
    }
    layout::check_way(root)
}

/// Windows keeps no such trap: an administrator's files are the user's there too.
fn is_same_owner(one: &Path, other: &Path) -> bool {
    #[cfg(unix)]
    let owner = |path| {
        let file = fs::metadata(path).ok()?;
        Some(std::os::unix::fs::MetadataExt::uid(&file))
    };
    #[cfg(not(unix))]
    let owner = |_: &Path| Some(0);
    owner(one) == owner(other)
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

fn sum_of<'a>(name: &str, sums: &'a str) -> Result<&'a str, String> {
    let mut entries = entries(sums);
    let entry = entries.find(|(_, file)| *file == name);
    let (sum, _) = entry.ok_or_else(|| format!("the latest release has no {name}"))?;
    Ok(sum)
}

struct Releases(String);

impl Releases {
    fn find() -> Result<Self, String> {
        let address = env::var("MD_EXPORT_RELEASES").unwrap_or_default();
        let address = match address.trim_end_matches('/') {
            "" => RELEASES,
            address => address,
        };
        if !["https://", "file://"]
            .iter()
            .any(|start| address.starts_with(start))
        {
            return Err("MD_EXPORT_RELEASES must start with https:// or file://".into());
        }
        Ok(Self(address.into()))
    }

    fn address(&self, path: &str) -> String {
        format!("{}/{path}", self.0)
    }

    fn get(&self, path: &str) -> Result<Vec<u8>, String> {
        fetch(&self.address(path)).map_err(|error| plain(&error))
    }
}
