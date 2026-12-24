//! The user's list of the directories whose configs may add plugins.

use std::{
    collections::BTreeSet,
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    Failure,
    config::{Place, global_folder, is_missing, read, shown, user_folder, without_prefix},
    convert::write,
};

const VERSION: u32 = 1;

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Lets the config in a directory, but not in those inside it, add plugins
    Add { directory: PathBuf },
    /// Shows each trusted directory
    List,
    /// Stops trusting a directory
    Remove { directory: PathBuf },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Trusted {
    version: u32,
    /// Real paths, without links.
    directories: BTreeSet<String>,
}

impl Default for Trusted {
    fn default() -> Self {
        Self {
            version: VERSION,
            directories: BTreeSet::new(),
        }
    }
}

impl Trusted {
    fn load(path: &Path) -> io::Result<Self> {
        let text = match read(path, Place::User) {
            Err(error) if is_missing(&error) => return Ok(Self::default()),
            text => text?,
        };
        let trusted: Self = serde_json::from_str(&text)?;
        if trusted.version != VERSION {
            let message = format!("version {} is not supported", trusted.version);
            return Err(io::Error::other(message));
        }
        Ok(trusted)
    }

    /// Changes the list, unless `change` says there is nothing to. Waits for any other change to it.
    fn update(path: &Path, change: impl FnOnce(&mut Self) -> bool) -> io::Result<bool> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let lock = fs::File::create(path.with_extension("lock"))?;
        lock.lock()?;
        let mut trusted = Self::load(path)?;
        let is_changed = change(&mut trusted);
        if is_changed {
            trusted.save(path)?;
        }
        Ok(is_changed)
    }

    fn save(&self, path: &Path) -> io::Result<()> {
        let mut text = serde_json::to_vec_pretty(self)?;
        text.push(b'\n');
        write(path, &text)
    }
}

/// Whether the user trusts the current directory, as they do that of their own config or the computer's.
pub(crate) fn covers_here() -> Result<bool, Failure> {
    let here = env::current_dir().and_then(|here| real_path(&here));
    let here = here.map_err(|error| Failure::Usage(format!("current directory: {error}")))?;
    let mut own = [user_folder(), global_folder()].into_iter().flatten();
    if own.any(|folder| real_path(&folder).is_ok_and(|folder| folder == here)) {
        return Ok(true);
    }
    let Some(list) = list_file() else {
        return Ok(false);
    };
    let trusted = Trusted::load(&list).map_err(|error| wrong(&list, &error))?;
    Ok(trusted.directories.contains(&here))
}

pub(crate) fn run(command: &Command) -> Result<(), Failure> {
    let list = list_file().ok_or_else(|| {
        let message = "there is no user config directory to keep the list in; use --config instead";
        Failure::Usage(message.into())
    })?;
    let text = match command {
        Command::List => {
            let trusted = Trusted::load(&list).map_err(|error| wrong(&list, &error))?;
            let lines = trusted.directories.iter();
            lines.map(|path| shown(path.as_ref()) + "\n").collect()
        }
        Command::Add { directory } => {
            let path = real_path(directory).map_err(|error| wrong(directory, &error))?;
            if !Path::new(&path).is_dir() {
                return Err(wrong(directory, &"not a directory"));
            }
            let text = format!("Trusted: {}\n", shown(path.as_ref()));
            Trusted::update(&list, |trusted| trusted.directories.insert(path))
                .map_err(|error| wrong(&list, &error))?;
            text
        }
        Command::Remove { directory } => {
            let path = past_path(directory).map_err(|error| wrong(directory, &error))?;
            let is_removed = Trusted::update(&list, |trusted| trusted.directories.remove(&path))
                .map_err(|error| wrong(&list, &error))?;
            if !is_removed {
                return Err(wrong(directory, &"was not trusted"));
            }
            format!("No longer trusted: {}\n", shown(path.as_ref()))
        }
    };
    let written = io::stdout().lock().write_all(text.as_bytes());
    written.map_err(|error| Failure::Document(format!("stdout: {error}")))
}

fn list_file() -> Option<PathBuf> {
    Some(user_folder()?.join("trust.json"))
}

fn real_path(path: &Path) -> io::Result<String> {
    unicode(&without_prefix(path.canonicalize()?))
}

/// The real path of a directory that may be gone, by that of the nearest one around it.
fn past_path(path: &Path) -> io::Result<String> {
    let path = std::path::absolute(path)?;
    let known = path.ancestors().find_map(|around| {
        let gone = path.strip_prefix(around).ok()?;
        Some(around.canonicalize().ok()?.join(gone))
    });
    // Joining nothing adds a separator.
    unicode(&without_prefix(
        known.unwrap_or(path).components().collect(),
    ))
}

fn unicode(path: &Path) -> io::Result<String> {
    let text = path.to_str().map(String::from);
    text.ok_or_else(|| io::Error::other("its path is not Unicode"))
}

fn wrong(path: &Path, cause: &dyn std::fmt::Display) -> Failure {
    Failure::Usage(format!("{}: {cause}", shown(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_what_was_last_saved() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/trust.json");
        let mut trusted = Trusted::load(&path).unwrap();
        assert_eq!(trusted, Trusted::default());
        for directories in [&["/a", "C:\\b\n"][..], &["/a"], &[]] {
            trusted.directories = directories.iter().map(ToString::to_string).collect();
            let given = trusted.directories.clone();
            let update = |trusted: &mut Trusted| {
                trusted.directories = given;
                true
            };
            assert!(Trusted::update(&path, update).unwrap());
            assert_eq!(Trusted::load(&path).unwrap(), trusted);
        }
    }

    #[test]
    fn a_list_it_cannot_read_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("trust.json");
        for text in ["", "{}", r#"{"version": 1, "directories": [], "new": 1}"#] {
            fs::write(&path, text).unwrap();
            Trusted::load(&path).unwrap_err();
        }
    }

    #[test]
    fn changes_at_once_all_count() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("trust.json");
        std::thread::scope(|scope| {
            for number in 0..20 {
                let path = &path;
                let add =
                    move |trusted: &mut Trusted| trusted.directories.insert(number.to_string());
                scope.spawn(move || Trusted::update(path, add).unwrap());
            }
        });
        assert_eq!(Trusted::load(&path).unwrap().directories.len(), 20);
    }

    #[test]
    fn a_directory_that_is_gone_keeps_its_path() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("other")).unwrap();
        let gone = folder.path().join("gone");
        fs::create_dir(&gone).unwrap();
        let real = real_path(&gone).unwrap();
        assert_eq!(past_path(&gone).unwrap(), real);
        fs::remove_dir(&gone).unwrap();
        assert_eq!(past_path(&gone).unwrap(), real);
        assert_eq!(
            past_path(&folder.path().join("other/../gone")).unwrap(),
            real
        );
    }
}
