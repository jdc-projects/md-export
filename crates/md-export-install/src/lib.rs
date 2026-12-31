//! Installs the plugins and designs that a config takes from Git repositories, and the fonts it names from Google Fonts. Only
//! this uses the network, and only when asked to install or update. Never prints.

mod address;
mod archive;
mod designs;
mod folder;
mod fonts;
mod git;
mod google;
mod lock;
mod network;

use std::{
    collections::BTreeSet,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use md_export_core::{GitPlugin, GitSource, Listener, MANIFESTS, read_manifest};
use sha2::{Digest, Sha256};

use address::Address;
use folder::Folder;
use lock::{Downloaded, Locked};

pub use address::source;
pub use archive::unpack_new as unpack;
pub use designs::WantedDesign;
pub use fonts::WantedFont;
pub use lock::Lock;
pub use network::{Answer, fetch, first_answer};

/// How the names of folders start that an install works in.
const TEMPORARY: &str = ".new-";
const LONGEST_INSTALL: Duration = Duration::from_hours(24);

/// What one config uses, and where every config's is kept.
#[derive(Clone, Debug)]
pub struct Installs {
    /// Holds each version of each repository in a folder of its own.
    pub plugins: PathBuf,
    /// The same for repositories with designs, apart as they may lack what a plugin downloads.
    pub designs: PathBuf,
    /// The same for each font.
    pub fonts: PathBuf,
    pub lock: Lock,
    /// Owners of repositories, such as `github.com/jdc-projects`.
    pub trusted: BTreeSet<String>,
    /// Hears of each folder that something is, or would be, installed in.
    pub listener: Listener,
}

/// A plugin that is yet to be installed.
pub struct Wanted {
    pub plugin: GitPlugin,
    pub commit: String,
    address: Address,
    /// The trusted places that the repository is in.
    sources: Vec<String>,
    /// In the repository, and empty for its root.
    path: String,
}

impl Installs {
    /// The directory of an installed plugin.
    ///
    /// # Errors
    /// If it is not from a trusted owner, or not installed.
    pub fn locate(&self, plugin: &GitPlugin) -> Result<PathBuf, String> {
        let (address, _) = self.trusted_address(plugin)?;
        let path = path_of(&plugin.source)?;
        let version = self.lock.of(plugin).map(|locked| {
            // Joining nothing would add a separator.
            self.version(&address, &path, locked)
        });
        if let Some(version) = &version {
            self.listener.tell(version);
        }
        match version.filter(|version| version.is_dir()) {
            Some(version) if path.is_empty() => Ok(version),
            Some(version) => Ok(version.join(path)),
            None => Err("not installed; run `md-export install`".into()),
        }
    }

    /// Whether every plugin is from a trusted owner, without asking any repository for anything.
    ///
    /// # Errors
    /// For each that is not, or whose settings have a mistake.
    pub fn check(&self, plugins: &[GitPlugin]) -> Result<(), String> {
        let checked = each(plugins, |plugin| {
            let path = path_of(&plugin.source);
            let checked = path.and_then(|_| self.trusted_address(plugin));
            checked.map_err(|error| named(&plugin.name, &error))
        });
        checked.map(drop)
    }

    /// What there is to install. `is_update` asks again where each tag and branch leads.
    ///
    /// # Errors
    /// Those of every plugin that cannot be installed.
    pub fn plan(&self, plugins: &[GitPlugin], is_update: bool) -> Result<Vec<Wanted>, String> {
        self.check(plugins)?;
        let wanted = each(plugins, |plugin| {
            let wanted = self.wanted(plugin, is_update);
            wanted.map_err(|error| named(&plugin.name, &error))
        })?;
        Ok(wanted.into_iter().flatten().collect())
    }

    fn wanted(&self, plugin: &GitPlugin, is_update: bool) -> Result<Option<Wanted>, String> {
        let (address, sources) = self.trusted_address(plugin)?;
        let path = path_of(&plugin.source)?;
        let locked = self.lock.of(plugin);
        let commit = match locked {
            Some(locked) if !is_update => locked.commit.clone(),
            _ => git::resolve(&address, &plugin.source.reference)?,
        };
        let is_installed = locked.is_some_and(|locked| {
            locked.commit == commit && self.version(&address, &path, locked).is_dir()
        });
        Ok((!is_installed).then(|| Wanted {
            plugin: plugin.clone(),
            commit,
            address,
            sources,
            path,
        }))
    }

    /// Fetches a plugin, and notes in [`Self::lock`] what it got.
    ///
    /// # Errors
    /// If it cannot, or gets something else than the lock says.
    pub fn install(&mut self, wanted: &Wanted) -> Result<(), String> {
        let name = &wanted.plugin.name;
        self.fetch(wanted)
            .map(|locked| self.lock.put(name, locked))
            .map_err(|error| named(name, &error))
    }

    fn fetch(&self, wanted: &Wanted) -> Result<Locked, String> {
        add_folder(&self.plugins, |temporary| {
            let files = Folder::new(temporary.join("files"));
            git::export(
                &temporary.join("git"),
                &wanted.address,
                &wanted.commit,
                &files,
            )?;

            let plugin = files.inside(&wanted.path);
            if !plugin.root().is_dir() {
                return Err(format!("{} has no folder {:?}", wanted.commit, wanted.path));
            }
            let mut locked = self.lock.start(wanted);
            add_download(wanted, &plugin, &mut locked)?;
            let version = self.version(&wanted.address, &wanted.path, &locked);
            Ok((version, locked))
        })
    }

    /// With the trusted places it is in.
    fn trusted_address(&self, plugin: &GitPlugin) -> Result<(Address, Vec<String>), String> {
        let address = Address::repository(&plugin.source.git)?;
        let sources = self.trusted.iter().filter(|source| address.is_from(source));
        let sources: Vec<_> = sources.cloned().collect();
        if !sources.is_empty() {
            return Ok((address, sources));
        }
        let owner = address.owner();
        Err(format!(
            "{owner} is not trusted; if you trust its programs, run `md-export trust add {owner}`"
        ))
    }

    /// Where a repository's files at a commit are, with a download that only the lock file can tell from another.
    fn version(&self, address: &Address, path: &str, locked: &Locked) -> PathBuf {
        let commit = &locked.commit;
        let sum = locked.sum().unwrap_or_default();
        let hash = checksum(format!("{commit}\n{path}\n{sum}"));
        folder_of(&self.plugins, address).join(format!("{commit:.12}-{hash:.16}"))
    }
}

/// Where the versions of a repository are in `store`.
fn folder_of(store: &Path, address: &Address) -> PathBuf {
    let mut folder = store.to_owned();
    folder.extend(address.place().replace(':', "_").split('/'));
    folder
}

/// In the repository, and empty for its root.
fn path_of(source: &GitSource) -> Result<String, String> {
    folder::inside(source.path.as_deref().unwrap_or_default())
}

/// Makes a folder in `store` in one step. `make` fills the folder `files` in the one it is given, and says where that goes.
fn add_folder<T>(
    store: &Path,
    make: impl FnOnce(&Path) -> Result<(PathBuf, T), String>,
) -> Result<T, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", store.display());
    fs::create_dir_all(store).map_err(failed)?;
    // Beside where it goes, so that it can move there in one step.
    remove_leftovers(store);
    let mut temporary = tempfile::Builder::new();
    let temporary = temporary.prefix(TEMPORARY).tempdir_in(store);
    let temporary = temporary.map_err(failed)?;
    let (version, result) = make(temporary.path())?;
    if let Some(around) = version.parent() {
        fs::create_dir_all(around).map_err(failed)?;
    }
    match fs::rename(temporary.path().join("files"), &version) {
        // Another run may have been first.
        Err(error) if !version.is_dir() => Err(failed(error)),
        _ => Ok(result),
    }
}

/// Those of runs that were killed, as others may still be going.
fn remove_leftovers(store: &Path) {
    let is_leftover = |entry: &fs::DirEntry| {
        let is_temporary = entry.file_name().to_string_lossy().starts_with(TEMPORARY);
        let changed = entry.metadata().and_then(|entry| entry.modified()).ok();
        let age = changed.and_then(|changed| changed.elapsed().ok());
        is_temporary && age.is_some_and(|age| age > LONGEST_INSTALL)
    };
    let entries = fs::read_dir(store).into_iter().flatten().flatten();
    for entry in entries.filter(is_leftover) {
        let _ = fs::remove_dir_all(entry.path()); // or next time
    }
}

/// Unpacks what the plugin's manifest says to download for this computer, if anything.
fn add_download(wanted: &Wanted, plugin: &Folder, locked: &mut Locked) -> Result<(), String> {
    let manifest = read_manifest(plugin.root())?;
    if manifest.name != wanted.plugin.name {
        return Err(format!("the plugin there is {:?}", manifest.name));
    }
    let Some((platform, download)) = manifest.download()? else {
        locked.downloads.clear();
        return Ok(());
    };
    let address = Address::file(&download.url)?;
    if !wanted.sources.iter().any(|source| address.is_from(source)) {
        let sources = wanted.sources.join(" or ");
        return Err(format!("its download, {address}, is not from {sources}"));
    }
    let archive = network::download(&address, wanted.address.host())?;
    let sum = checksum(&archive);
    let is_wrong = |expected: &String| !expected.eq_ignore_ascii_case(&sum);
    if download.sha256.as_ref().is_some_and(is_wrong) {
        return Err(format!(
            "{address} does not have the checksum in the manifest"
        ));
    }
    if download.sha256.is_none() {
        let url = address.to_string();
        let known = locked.downloads.get(platform);
        let known = known.filter(|known| known.url == url);
        if known.is_some_and(|known| is_wrong(&known.sha256)) {
            return Err(format!(
                "{address} has changed since it was first installed; if you know why, remove the plugin from the lock file"
            ));
        }
        let downloaded = Downloaded { url, sha256: sum };
        locked.downloads.insert(platform.into(), downloaded);
    } else {
        locked.downloads.remove(platform);
    }
    archive::unpack(&address.to_string(), &archive, plugin, &MANIFESTS)?;
    if let Some(program) = manifest.command.first()
        && program.contains(std::path::is_separator)
    {
        plugin.allow_running(program)?;
    }
    Ok(())
}

/// Tries them all, for every error at once.
fn each<P, T>(all: &[P], try_one: impl Fn(&P) -> Result<T, String>) -> Result<Vec<T>, String> {
    let mut done = vec![];
    let mut errors = vec![];
    for one in all {
        match try_one(one) {
            Ok(result) => done.push(result),
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(done)
    } else {
        Err(errors.join("\n"))
    }
}

fn named(name: &str, error: &str) -> String {
    format!("plugins.{name}.git: {error}")
}

/// The SHA-256 of `data`, as files of checksums write it.
pub fn checksum(data: impl AsRef<[u8]>) -> String {
    let digest = Sha256::digest(data);
    digest.iter().fold(String::new(), |mut sum, byte| {
        let _ = write!(sum, "{byte:02x}");
        sum
    })
}
