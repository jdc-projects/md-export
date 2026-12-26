//! Installs the plugins that a config takes from Git repositories. Only this uses the network, and only when asked to
//! install. Never prints.

mod address;
mod archive;
mod folder;
mod git;
mod lock;
mod network;

use std::{collections::BTreeSet, fs, path::PathBuf};

use md_export_core::{GitPlugin, MANIFESTS, read_manifest};
use sha2::{Digest, Sha256};

use address::Address;
use folder::Folder;
use lock::Locked;

pub use address::source;
pub use lock::Lock;

/// The plugins of one config, and where every config's are kept.
pub struct Plugins {
    /// Holds each version of each repository in a folder of its own.
    pub store: PathBuf,
    pub lock: Lock,
    /// Owners of repositories, such as `github.com/jdc-projects`.
    pub trusted: BTreeSet<String>,
}

/// A plugin that is yet to be installed.
pub struct Wanted {
    pub plugin: GitPlugin,
    pub commit: String,
    address: Address,
    /// In the repository, and empty for its root.
    path: String,
}

impl Plugins {
    /// The directory of an installed plugin.
    ///
    /// # Errors
    /// If it is not from a trusted owner, or not installed.
    pub fn locate(&self, plugin: &GitPlugin) -> Result<PathBuf, String> {
        let address = self.trusted_address(plugin)?;
        let path = folder::inside(plugin.path.as_deref().unwrap_or_default())?;
        let version = self.lock.of(plugin).map(|locked| {
            // Joining nothing would add a separator.
            self.version(&address, &path, locked)
        });
        match version.filter(|version| version.is_dir()) {
            Some(version) if path.is_empty() => Ok(version),
            Some(version) => Ok(version.join(path)),
            None => Err("not installed; run `md-export plugins install`".into()),
        }
    }

    /// What there is to install. `is_update` asks again where each tag and branch leads.
    ///
    /// # Errors
    /// Those of every plugin that cannot be installed.
    pub fn plan(&self, plugins: &[GitPlugin], is_update: bool) -> Result<Vec<Wanted>, String> {
        // All of them, before asking any repository for anything.
        let addresses = each(plugins, |plugin| {
            Ok((plugin, self.trusted_address(plugin)?))
        })?;
        let wanted = each(&addresses, |(plugin, address)| {
            self.wanted(plugin, address, is_update)
        })?;
        Ok(wanted.into_iter().flatten().collect())
    }

    fn wanted(
        &self,
        plugin: &GitPlugin,
        address: &Address,
        is_update: bool,
    ) -> Result<Option<Wanted>, String> {
        let path = folder::inside(plugin.path.as_deref().unwrap_or_default())?;
        let locked = self.lock.of(plugin);
        let commit = match locked {
            Some(locked) if !is_update => locked.commit.clone(),
            _ => git::resolve(address, &plugin.reference)?,
        };
        let is_installed = locked.is_some_and(|locked| {
            locked.commit == commit && self.version(address, &path, locked).is_dir()
        });
        Ok((!is_installed).then(|| Wanted {
            plugin: plugin.clone(),
            commit,
            address: address.clone(),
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
        let failed = |error: std::io::Error| format!("{}: {error}", self.store.display());
        fs::create_dir_all(&self.store).map_err(failed)?;
        // Beside where it goes, so that it can move there in one step.
        let temporary = tempfile::tempdir_in(&self.store).map_err(failed)?;
        let files = Folder::new(temporary.path().join("files"));
        git::export(&temporary.path().join("git"), wanted, &files)?;

        let plugin = files.inside(&wanted.path);
        if !plugin.root().is_dir() {
            return Err(format!("{} has no folder {:?}", wanted.commit, wanted.path));
        }
        let mut locked = self.lock.start(wanted);
        add_download(wanted, &plugin, &mut locked)?;

        let version = self.version(&wanted.address, &wanted.path, &locked);
        if let Some(around) = version.parent() {
            fs::create_dir_all(around).map_err(failed)?;
        }
        match fs::rename(files.root(), &version) {
            // Another run may have been first.
            Err(error) if !version.is_dir() => Err(failed(error)),
            _ => Ok(locked),
        }
    }

    fn trusted_address(&self, plugin: &GitPlugin) -> Result<Address, String> {
        let address = Address::repository(&plugin.git)?;
        if self.trusted.iter().any(|source| address.is_from(source)) {
            return Ok(address);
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
        let hash = format!("{:x}", Sha256::digest(format!("{commit}\n{path}\n{sum}")));
        let mut folder = self.store.clone();
        folder.extend(address.place().replace(':', "_").split('/'));
        folder.join(format!("{commit:.12}-{hash:.16}"))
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
    if !address.is_from(&wanted.address.owner()) {
        let owner = wanted.address.owner();
        return Err(format!("its download, {address}, is not from {owner}"));
    }
    let archive = network::download(&address, wanted.address.host())?;
    let sum = format!("{:x}", Sha256::digest(&archive));
    let is_wrong = |expected: &String| !expected.eq_ignore_ascii_case(&sum);
    if download.sha256.as_ref().is_some_and(is_wrong) {
        return Err(format!(
            "{address} does not have the checksum in the manifest"
        ));
    }
    if download.sha256.is_none() {
        if locked.downloads.get(platform).is_some_and(is_wrong) {
            return Err(format!(
                "{address} has changed since it was first installed; if you know why, remove the plugin from the lock file"
            ));
        }
        locked.downloads.insert(platform.into(), sum);
    }
    archive::unpack(&address, &archive, plugin, &MANIFESTS)?;
    if let Some(program) = manifest.command.first()
        && program.contains(std::path::is_separator)
    {
        plugin.allow_running(program)?;
    }
    Ok(())
}

/// Tries them all, for every error at once.
fn each<'a, T, R>(
    plugins: &'a [T],
    try_one: impl Fn(&'a T) -> Result<R, String>,
) -> Result<Vec<R>, String>
where
    T: Named,
{
    let mut done = vec![];
    let mut errors = vec![];
    for plugin in plugins {
        match try_one(plugin) {
            Ok(result) => done.push(result),
            Err(error) => errors.push(named(plugin.name(), &error)),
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

trait Named {
    fn name(&self) -> &str;
}

impl Named for GitPlugin {
    fn name(&self) -> &str {
        &self.name
    }
}

impl Named for (&GitPlugin, Address) {
    fn name(&self) -> &str {
        &self.0.name
    }
}
