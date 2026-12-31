use std::{
    collections::BTreeSet,
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use md_export_core::{
    Allowed, Config, Error, FontFile, GitFolder, GitPlugin, GitSource, Installed, Listener,
    LocateDesign, SettingsFormat, design_needs, fonts, git_plugins,
};
use md_export_install::{Installs, Lock};
use serde_json::Value;
use tracing::warn;

use crate::{
    Failure,
    convert::{new_file, write},
    trust, watch,
};

const DISCOVERED: [&str; 3] = ["md-export.yaml", "md-export.yml", "md-export.toml"];
const LARGEST: u64 = 1 << 20;

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Checks the config, and shows each value and where it came from
    Check,
}

#[derive(clap::Args)]
pub(crate) struct Variables {
    /// The value of a variable, which wins over any other; can be given more than once
    #[arg(long, value_name = "NAME=VALUE", value_parser = variable)]
    pub(crate) set: Vec<(String, String)>,
}

fn variable(text: &str) -> Result<(String, String), &'static str> {
    let (name, value) = text.split_once('=').ok_or("needs a `=` after the name")?;
    Ok((name.trim().into(), value.into()))
}

/// Where a config was found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Place {
    Named,
    Local,
    User,
    Global,
}

/// The config file in use, if there is one.
pub(crate) struct Source {
    name: String,
    text: Option<(String, SettingsFormat, Place)>,
    path: PathBuf,
    folder: PathBuf,
    /// What `--design` says, which wins over the config.
    other_design: Option<Value>,
    /// What `--set` says.
    variables: Vec<(String, String)>,
}

impl Source {
    pub(crate) fn find(named: Option<&Path>) -> Result<Self, Failure> {
        let variable = env::var_os("MD_EXPORT_CONFIG").filter(|value| !value.is_empty());
        let variable = variable.map(|path| {
            let path = PathBuf::from(path);
            // One set for good would otherwise choose the config of every project the user goes to.
            let is_relative = path.is_relative();
            (
                if is_relative {
                    Place::Local
                } else {
                    Place::Named
                },
                path,
            )
        });
        let named = named.map(|path| (Place::Named, path.into())).or(variable);
        let folders = [
            (Place::Local, Some(PathBuf::new())),
            (Place::User, user_folder()),
            (Place::Global, global_folder()),
        ];
        Self::at(choose(named, folders)?)
    }

    /// The file at that place, if there is one.
    fn at(found: Option<(Place, PathBuf)>) -> Result<Self, Failure> {
        let Some((place, path)) = found else {
            return Ok(Self {
                name: String::new(),
                text: None,
                path: PathBuf::new(),
                folder: PathBuf::new(),
                other_design: None,
                variables: vec![],
            });
        };
        let name = shown(&path);
        let wrong = |message: String| Failure::Usage(format!("{name}: {message}"));
        let format = SettingsFormat::of(&path)
            .ok_or_else(|| wrong("must end in .yaml, .yml or .toml".into()))?;
        let text = read(&path, place).map_err(|error| wrong(error.to_string()))?;
        Ok(Self {
            name,
            text: Some((text, format, place)),
            folder: path.parent().map_or_else(PathBuf::new, PathBuf::from),
            path,
            other_design: None,
            variables: vec![],
        })
    }

    pub(crate) fn with_variables(self, variables: &[(String, String)]) -> Self {
        Self {
            variables: variables.into(),
            ..self
        }
    }

    /// Those that the config takes from Git repositories.
    pub(crate) fn git_plugins(&self) -> Result<Vec<GitPlugin>, Failure> {
        let Some((text, format, _)) = &self.text else {
            return Ok(vec![]);
        };
        git_plugins(text, *format).map_err(|error| self.failure(&error))
    }

    /// Those that the config names from Google Fonts.
    pub(crate) fn fonts(&self) -> Result<Vec<String>, Failure> {
        let Some((text, format, _)) = &self.text else {
            return Ok(vec![]);
        };
        fonts(text, *format).map_err(|error| self.failure(&error))
    }

    /// What the designs of the config and its jobs need, with those `installs` has.
    pub(crate) fn needs(&self, installs: &Installs) -> Result<Needs, Failure> {
        let Some((text, format, _)) = &self.text else {
            return Ok(Needs::default());
        };
        let designs = Arc::new(Mutex::new(vec![]));
        let (seen, installs) = (Arc::clone(&designs), installs.clone());
        let locate = move |source: &GitSource| {
            let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
            if !seen.contains(source) {
                seen.push(source.clone());
            }
            drop(seen);
            find_design(&installs, source)
        };
        let installed = installed()?.with_git_designs(LocateDesign::new(locate));
        let needs = design_needs(text, *format, &self.folder, &installed);
        let needs = needs.map_err(|error| self.failure(&error))?;
        let designs = designs.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Needs {
            designs: designs.clone(),
            fonts: needs.fonts,
            failure: needs.errors.first().map(|error| self.failure(error)),
        })
    }

    /// What came with md-export, with the designs from Git that the lock file has.
    pub(crate) fn installed(&self) -> Result<Installed, Failure> {
        let lock = self.lock_file();
        let locate = move |source: &GitSource| {
            // Only now, as most configs have no such design.
            let installs = installs(&lock, BTreeSet::new());
            find_design(
                &installs.map_err(|failure| failure.message().to_owned())?,
                source,
            )
        };
        Ok(installed()?.with_git_designs(LocateDesign::new(locate)))
    }

    /// Beside the config, and shared with it.
    fn lock_file(&self) -> PathBuf {
        self.path.with_extension("lock")
    }

    /// Fails if the lock file cannot be written, which is better known before a download than after it.
    pub(crate) fn check_lock_file(&self) -> Result<(), Failure> {
        let made = new_file(&self.folder);
        made.map(drop).map_err(|error| self.lock_failure(&error))
    }

    pub(crate) fn save_lock(&self, lock: &Lock, saved: &mut Lock) -> Result<(), Failure> {
        if lock == saved {
            return Ok(());
        }
        let written = write(&self.lock_file(), lock.text().as_bytes());
        written.map_err(|error| self.lock_failure(&error))?;
        saved.clone_from(lock);
        Ok(())
    }

    fn lock_failure(&self, error: &io::Error) -> Failure {
        let advice = match self.text {
            Some((_, _, Place::Global)) => {
                "; an administrator must install what it uses once first"
            }
            _ => "",
        };
        let path = shown(&self.lock_file());
        Failure::Document(format!("cannot write {path}: {error}{advice}"))
    }

    /// Where those are, or would be.
    pub(crate) fn installs(&self) -> Result<Installs, Failure> {
        installs(&self.lock_file(), trust::sources()?)
    }

    pub(crate) fn read(&self) -> Result<Config, Failure> {
        let installed = self.installed()?;
        let installed = installed.with_variables(self.variables.iter().cloned());
        let mut installed = installed.map_err(|error| Failure::Usage(format!("--set: {error}")))?;
        if let Some(design) = &self.other_design {
            installed = installed.looking_as(design.clone());
        }
        let Some((text, format, place)) = &self.text else {
            return Config::without_file(&installed).map_err(|error| self.failure(&error));
        };
        // Most configs have none, and so need no lock file or list of trusted owners.
        let installs = if self.git_plugins()?.is_empty() {
            None
        } else {
            Some(self.installs()?)
        };
        let locate = |plugin: &GitPlugin| match &installs {
            Some(installs) => installs.locate(plugin),
            None => Err("not installed".into()),
        };
        let parse =
            |allowed| Config::parse(text, *format, &self.folder, allowed, &installed, &locate);
        // The user, or an administrator, chose any other than a local one.
        if *place != Place::Local {
            return parse(Allowed::Any).map_err(|error| self.failure(&error));
        }
        match parse(Allowed::Installed) {
            // Only now, as most projects add none and need no list.
            Err(Error::Untrusted { .. }) if trust::covers_here()? => parse(Allowed::Any),
            result => result,
        }
        .map_err(|error| self.failure(&error))
    }

    /// With the files of its fonts, all of which converting needs. It looks as `design` says, if that is there.
    pub(crate) fn read_to_convert(&mut self, design: Option<&Value>) -> Result<Config, Failure> {
        self.other_design = design.cloned();
        let mut config = self.read()?;
        let own = self.fonts()?;
        self.find_fonts(&mut config, |family| {
            let is_of_design = self.other_design.is_some() && !own.iter().any(|own| own == family);
            Err(missing(is_of_design))
        })?;
        Ok(config)
    }

    /// `missing` says what to do for one that is not installed.
    fn find_fonts(
        &self,
        config: &mut Config,
        missing: impl Fn(&str) -> Result<Option<Vec<FontFile>>, String>,
    ) -> Result<(), Failure> {
        if config.needed_fonts().is_empty() {
            return Ok(());
        }
        let installs = self.installs()?;
        let found = config.find_fonts(&|family| match installs.locate_font(family)? {
            None => missing(family),
            found => Ok(found),
        });
        found.map_err(|error| self.failure(&error))
    }

    /// Whether this, the user's own or the computer's says not to look for a newer version. One of those that cannot be read
    /// may say so.
    pub(crate) fn forbids_upgrade_check(&self) -> bool {
        !self.allows_upgrade_check() || Self::is_upgrade_check_off_elsewhere()
    }

    fn is_upgrade_check_off_elsewhere() -> bool {
        let others = [
            (Place::User, user_folder()),
            (Place::Global, global_folder()),
        ];
        others.into_iter().any(|place| {
            let source = choose(None, [place]).and_then(Self::at);
            !source.is_ok_and(|source| source.allows_upgrade_check())
        })
    }

    fn allows_upgrade_check(&self) -> bool {
        self.text.as_ref().is_none_or(|(text, format, _)| {
            Config::allows_upgrade_check(text, *format).unwrap_or(false)
        })
    }

    /// Where the paths in jobs start. A config for every project means the current directory.
    pub(crate) fn base(&self) -> PathBuf {
        let folder = match self.text {
            Some((_, _, Place::Named | Place::Local)) => self.folder.clone(),
            _ => PathBuf::new(),
        };
        // Elsewhere than on Windows, `..` after a linked directory depends on where the link leads.
        if cfg!(unix) && folder.components().any(|part| part == Component::ParentDir) {
            return folder.canonicalize().unwrap_or(folder);
        }
        folder
    }

    /// One with `text` in place of the config, but for the fonts that this names.
    pub(crate) fn with_text(mut self, text: String) -> Self {
        self.name = "preview".into();
        self.text = Some((text, SettingsFormat::Yaml, Place::Named));
        self
    }

    pub(crate) fn failure(&self, error: &Error) -> Failure {
        let name = &self.name;
        let message = match error {
            Error::Config { key, .. }
                if self.other_design.is_some() && key.starts_with("design") =>
            {
                format!("--{error}")
            }
            Error::Untrusted { .. } => format!(
                "{name}: {error}, but this directory is not trusted; if you trust what it holds, run `md-export trust add .`"
            ),
            _ if self.text.is_some() => format!("{name}: {error}"),
            _ => error.to_string(),
        };
        match error {
            Error::Plugin { .. } => Failure::Plugin(message),
            _ => Failure::Usage(message),
        }
    }
}

/// What designs need that is not in the config itself.
#[derive(Default)]
pub(crate) struct Needs {
    /// Those from Git repositories, as far as can be known without those that are not installed.
    pub(crate) designs: Vec<GitSource>,
    pub(crate) fonts: Vec<String>,
    /// Why there may be more, if so.
    pub(crate) failure: Option<Failure>,
}

fn find_design(installs: &Installs, source: &GitSource) -> Result<GitFolder, String> {
    installs.locate_design(source)?.ok_or_else(|| missing(true))
}

/// `is_of_design` is for what no config may ask for yet.
fn missing(is_of_design: bool) -> String {
    let more = if is_of_design {
        " with a config that has this design"
    } else {
        ""
    };
    format!("not installed; run `md-export install`{more}")
}

/// Those that a lock file has, and where they are or would be.
fn installs(path: &Path, trusted: BTreeSet<String>) -> Result<Installs, Failure> {
    let wrong = |error: String| Failure::Usage(format!("{}: {error}", shown(path)));
    let lock = match read(path, Place::Local) {
        Err(error) if is_missing(&error) => Lock::default(),
        text => {
            let text = text.map_err(|error| wrong(error.to_string()))?;
            Lock::parse(&text).map_err(wrong)?
        }
    };
    let folder = |name| {
        data_folder(name).ok_or_else(|| {
            let message = format!("there is no user data directory to keep {name} in");
            Failure::Usage(message)
        })
    };
    Ok(Installs {
        plugins: folder("plugins")?,
        designs: folder("designs")?,
        fonts: folder("fonts")?,
        lock,
        trusted,
        listener: Listener::new(watch::note),
    })
}

/// What is beside the real program, never what a link to it, the current folder or `PATH` has.
fn installed() -> Result<Installed, Failure> {
    let folder = program_folder();
    let folder = folder.map_err(|error| Failure::Usage(format!("installation: {error}")))?;
    let installed = Installed::read(&folder);
    let installed = installed.map_err(|error| Failure::Usage(error.to_string()))?;
    Ok(installed
        .with_designs(designs_folder())
        .with_listener(Listener::new(watch::note)))
}

/// The one that holds the real program, following any link to it.
pub(crate) fn program_folder() -> io::Result<PathBuf> {
    let program = without_prefix(env::current_exe()?.canonicalize()?);
    Ok(program.parent().unwrap_or(Path::new("/")).into())
}

/// Without the `\\?\` that `canonicalize` puts before a Windows path, as some programs cannot use it.
pub(crate) fn without_prefix(path: PathBuf) -> PathBuf {
    let short = path.to_str().and_then(|path| path.strip_prefix(r"\\?\"));
    match short {
        Some(short) if short.as_bytes().get(1) == Some(&b':') => short.into(),
        Some(short) if short.starts_with(r"UNC\") => format!(r"\\{}", &short[4..]).into(),
        _ => path,
    }
}

/// The first config there is, looking in `folders` in order. They are never merged.
fn choose(
    named: Option<(Place, PathBuf)>,
    folders: impl IntoIterator<Item = (Place, Option<PathBuf>)>,
) -> Result<Option<(Place, PathBuf)>, Failure> {
    if named.is_some() {
        return Ok(named);
    }
    for (place, folder) in folders {
        if let Some(path) = folder.map_or(Ok(None), |folder| discover(&folder))? {
            return Ok(Some((place, path)));
        }
    }
    Ok(None)
}

/// Where the user's own settings are, unless the system does not say.
pub(crate) fn user_folder() -> Option<PathBuf> {
    let settings = if cfg!(windows) {
        folder_in("APPDATA")
    } else {
        folder_in("XDG_CONFIG_HOME").or_else(|| Some(home_folder()?.join(".config")))
    };
    Some(settings?.join("md-export"))
}

/// Where the user's own designs are.
pub(crate) fn designs_folder() -> Option<PathBuf> {
    Some(user_folder()?.join("designs"))
}

pub(crate) fn global_folder() -> Option<PathBuf> {
    let settings = if cfg!(windows) {
        folder_in("ProgramFiles")
    } else {
        Some("/etc".into())
    };
    Some(settings?.join("md-export"))
}

/// Where to keep what can be found out again.
pub(crate) fn cache_folder() -> Option<PathBuf> {
    if cfg!(windows) {
        return data_folder("cache");
    }
    let cache = folder_in("XDG_CACHE_HOME").or_else(|| Some(home_folder()?.join(".cache")));
    Some(cache?.join("md-export"))
}

/// Where what was installed for every config is: `plugins` or `fonts`. Not in the folder of the install script, which puts
/// nothing else there.
fn data_folder(name: &str) -> Option<PathBuf> {
    if cfg!(windows) {
        return Some(folder_in("LOCALAPPDATA")?.join("md-export").join(name));
    }
    let data = folder_in("XDG_DATA_HOME").or_else(|| Some(home_folder()?.join(".local/share")));
    Some(data?.join(format!("md-export-{name}")))
}

pub(crate) fn home_folder() -> Option<PathBuf> {
    env::home_dir().filter(|home| home.is_absolute())
}

/// A relative folder is ignored, as the XDG specification asks: it would depend on the current one.
pub(crate) fn folder_in(variable: &str) -> Option<PathBuf> {
    let folder = env::var_os(variable).map(PathBuf::from);
    folder.filter(|folder| folder.is_absolute())
}

fn discover(folder: &Path) -> Result<Option<PathBuf>, Failure> {
    let mut found = vec![];
    for path in DISCOVERED.map(|name| folder.join(name)) {
        watch::note(&path);
        // Not `metadata`, for which a link to nothing would be missing.
        match fs::symlink_metadata(&path) {
            Ok(_) => found.push(path),
            Err(error) if is_missing(&error) => {}
            Err(error) => return Err(Failure::Usage(format!("{}: {error}", shown(&path)))),
        }
    }
    if let [one, other, ..] = &found[..] {
        return Err(Failure::Usage(format!(
            "{} and {} both exist; remove one, or name one with --config",
            shown(one),
            shown(other)
        )));
    }
    Ok(found.pop())
}

pub(crate) fn is_missing(error: &io::Error) -> bool {
    use io::ErrorKind::{NotADirectory, NotFound};
    matches!(error.kind(), NotFound | NotADirectory) // the latter as a home may be /dev/null
}

pub(crate) fn shown(path: &Path) -> String {
    path.display().to_string().replace(char::is_control, "?")
}

/// Only a file the user named may be a device or pipe, as reading one can wait for ever.
pub(crate) fn read(path: &Path, place: Place) -> io::Result<String> {
    watch::note(path);
    if place != Place::Named && !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("not an ordinary file"));
    }
    let mut data = vec![];
    File::open(path)?.take(LARGEST + 1).read_to_end(&mut data)?;
    if data.len() as u64 > LARGEST {
        return Err(io::Error::other("larger than 1 MB"));
    }
    String::from_utf8(data).map_err(|_| io::Error::other("not UTF-8 text"))
}

pub(crate) fn check(named: Option<&Path>) -> Result<(), Failure> {
    let source = Source::find(named)?;
    // What is not installed yet is no mistake in the config.
    let mut config = source.read()?;
    source.find_fonts(&mut config, |_| Ok(None))?;
    let warnings = md_export_core::check(&config).map_err(|error| source.failure(&error))?;
    for warning in warnings {
        warn!("{}: {warning}", source.name);
    }
    for job in config.jobs() {
        if let Err(error) = job.check_variables() {
            warn!("{}: {error}, unless `--set` gives one", source.name);
        }
    }
    let file = source.text.as_ref().map_or("none", |_| &source.name);
    let design = config.design_folder().map(|folder| {
        let folder = shown(&without_prefix(
            folder.canonicalize().unwrap_or(folder.into()),
        ));
        format!("# Design: in {folder}\n")
    });
    let design = design.unwrap_or_default();
    let settings = config.describe(&source.name);
    let is_off = source.allows_upgrade_check() && Source::is_upgrade_check_off_elsewhere();
    let off = if is_off {
        "# `upgrade_check` is off, as your own config or the computer's says\n"
    } else {
        ""
    };
    let text = format!("# Config file: {file}\n{design}{off}{settings}");
    let written = io::stdout().lock().write_all(text.as_bytes());
    written.map_err(|error| Failure::Document(format!("stdout: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACES: [Place; 4] = [Place::Named, Place::Local, Place::User, Place::Global];

    #[test]
    fn the_first_place_with_a_config_applies() {
        for present in 0..1 << PLACES.len() {
            let root = tempfile::tempdir().unwrap();
            let folders = PLACES.map(|place| root.path().join(format!("{place:?}")));
            let mut expected = None;
            let given = folders.iter().enumerate().rev();
            for (index, folder) in given.filter(|(index, _)| present & (1 << index) != 0) {
                let file = folder.join(DISCOVERED[index % DISCOVERED.len()]);
                fs::create_dir(folder).unwrap();
                fs::write(&file, "").unwrap();
                expected = Some((PLACES[index], file));
            }
            let [named, local, user, global] = folders;
            let named = named.join(DISCOVERED[0]);
            let folders = [
                (Place::Local, Some(local)),
                (Place::User, Some(user)),
                (Place::Global, Some(global)),
            ];
            let found = choose(named.exists().then_some((Place::Named, named)), folders);
            assert_eq!(found.ok(), Some(expected), "{present:04b}");
        }
    }

    #[test]
    fn a_folder_that_is_unknown_or_a_file_has_no_config() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("file");
        fs::write(&file, "").unwrap();
        fs::write(root.path().join("md-export.yml"), "").unwrap();
        let folders = [
            (Place::Local, Some(file)),
            (Place::User, None),
            (Place::Global, Some(root.path().into())),
        ];
        let expected = (Place::Global, root.path().join("md-export.yml"));
        assert_eq!(choose(None, folders).ok(), Some(Some(expected)));
    }
}
