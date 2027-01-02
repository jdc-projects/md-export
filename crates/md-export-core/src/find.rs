//! Finds the files that a job names.

use std::{
    collections::{HashMap, hash_map::Entry},
    ffi::OsStr,
    fs, io,
    path::{Component, Path, PathBuf},
};

use glob::MatchOptions;

/// Hidden files and directories are matched only by a name that starts with a dot too.
const RULES: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: true,
};

/// A path in which `*`, `?` and `[...]` match within a name, and `**` any directories.
pub(crate) struct Pattern {
    /// The part before any of those, without `.` or `..`.
    start: PathBuf,
    /// The rest, with `/` between names.
    rest: Option<glob::Pattern>,
    /// How many directories down the rest can reach.
    depth: usize,
    /// Whether the rest names anything hidden.
    hidden: bool,
}

impl Pattern {
    pub(crate) fn new(base: &Path, text: &str) -> Result<Self, String> {
        if text.is_empty() {
            return Err("must not be empty".into());
        }
        let mut start = base.to_path_buf();
        let mut rest: Vec<&str> = vec![];
        for part in Path::new(text).components() {
            match part {
                Component::CurDir => {}
                Component::Normal(name) if rest.is_empty() && !has_wildcard(name) => {
                    start.push(name);
                }
                Component::Normal(name) => rest.push(name.to_str().unwrap_or_default()),
                Component::ParentDir if rest.is_empty() => go_up(&mut start),
                Component::ParentDir => return Err("has `..` after a wildcard".into()),
                Component::Prefix(_) | Component::RootDir => start.push(part),
            }
        }
        let pattern = glob::Pattern::new(&rest.join("/")).map_err(|error| error.msg.to_owned())?;
        Ok(Self {
            start,
            depth: if rest.contains(&"**") {
                usize::MAX
            } else {
                rest.len()
            },
            hidden: rest.iter().any(|name| name.starts_with('.')),
            rest: (!rest.is_empty()).then_some(pattern),
        })
    }

    /// A directory stands for everything in it.
    fn excludes(&self, path: &Path) -> bool {
        let Ok(rest) = path.strip_prefix(&self.start) else {
            return false;
        };
        let Some(pattern) = &self.rest else {
            return true;
        };
        let mut around = rest.ancestors().filter_map(names);
        around.any(|path| pattern.matches_with(&path, RULES))
    }

    /// In order of path, whatever the file system's own order.
    fn files(&self, excluded: &[Self]) -> Result<Vec<PathBuf>, String> {
        let mut found = vec![];
        if self.rest.is_some() {
            self.walk(&self.start, 1, excluded, &mut found)?;
        } else if self.start.is_file() && !is_excluded(&self.start, excluded) {
            found.push(self.start.clone());
        }
        found.sort();
        Ok(found)
    }

    fn matches(&self, path: &Path) -> Result<bool, String> {
        let rest = path.strip_prefix(&self.start).unwrap_or(path);
        let rest = names(rest).ok_or_else(|| not_unicode(path))?;
        let pattern = self.rest.as_ref();
        Ok(pattern.is_some_and(|pattern| pattern.matches_with(&rest, RULES)))
    }

    /// Does not follow links to directories, which can lead in circles.
    fn walk(
        &self,
        folder: &Path,
        depth: usize,
        excluded: &[Self],
        found: &mut Vec<PathBuf>,
    ) -> Result<(), String> {
        let fail = |error: io::Error| format!("{}: {error}", folder.display());
        let entries = match fs::read_dir(folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            entries => entries.map_err(fail)?,
        };
        for entry in entries {
            let entry = entry.map_err(fail)?;
            let is_hidden = entry.file_name().as_encoded_bytes().starts_with(b".");
            if is_hidden && !self.hidden {
                continue;
            }
            let path = entry.path();
            if is_excluded(&path, excluded) {
                continue;
            }
            let is_folder = entry.file_type().map_err(fail)?.is_dir();
            if is_folder && depth < self.depth {
                self.walk(&path, depth + 1, excluded, found)?;
            } else if path.is_file() && self.matches(&path)? {
                found.push(path);
            }
        }
        Ok(())
    }
}

fn is_excluded(path: &Path, excluded: &[Pattern]) -> bool {
    excluded.iter().any(|pattern| pattern.excludes(path))
}

pub(crate) struct Found {
    pub(crate) path: PathBuf,
    /// Below the folder that holds the base and every file, with `/` between names.
    pub(crate) name: String,
    /// The same file by the other names that match.
    pub(crate) others: Vec<String>,
}

/// The files that `patterns` match and `excluded` do not, each once.
pub(crate) fn find(
    base: &Path,
    patterns: &[String],
    excluded: &[String],
) -> Result<Vec<Found>, String> {
    // An empty path cannot be made absolute alone.
    let base = std::path::absolute(Path::new(".").join(base)).map_err(|error| error.to_string())?;
    let base = without_dots(&base);
    // Elsewhere than on Windows, `..` after a linked directory depends on where the link leads.
    let is_above = |text: &String| Path::new(text).starts_with("..");
    let base = if cfg!(unix) && patterns.iter().any(is_above) {
        base.canonicalize().unwrap_or(base)
    } else {
        base
    };
    let excluded: Vec<_> = excluded
        .iter()
        .map(|text| Pattern::new(&base, text))
        .collect::<Result<_, _>>()?;
    let mut found: Vec<Vec<PathBuf>> = vec![];
    let mut places = HashMap::new();
    for text in patterns {
        let files = Pattern::new(&base, text)?.files(&excluded)?;
        if files.is_empty() {
            let but = if excluded.is_empty() {
                ""
            } else {
                " that `exclude` leaves"
            };
            return Err(format!("{text:?} matches no file{but}"));
        }
        for path in files {
            // Another way to the same file does not make it another.
            let real = path.canonicalize();
            let real = real.map_err(|error| format!("{}: {error}", path.display()))?;
            match places.entry(real) {
                Entry::Vacant(place) => {
                    place.insert(found.len());
                    found.push(vec![path]);
                }
                Entry::Occupied(place) => found[*place.get()].push(path),
            }
        }
    }
    let mut top = &*base;
    while let Some(outside) = found.iter().flatten().find(|path| !path.starts_with(top)) {
        top = top.parent().ok_or_else(|| {
            let (outside, base) = (outside.display(), base.display());
            format!("{outside} is not on the same drive as {base}")
        })?;
    }
    let named = |path: &PathBuf| {
        let name = path.strip_prefix(top).ok().and_then(names);
        name.ok_or_else(|| not_unicode(path))
    };
    let found = found.into_iter().map(|paths| {
        let mut all = paths.iter().map(named).collect::<Result<Vec<_>, _>>()?;
        Ok(Found {
            name: all.remove(0),
            others: all,
            path: paths.into_iter().next().unwrap_or_default(),
        })
    });
    found.collect()
}

fn not_unicode(path: &Path) -> String {
    format!("{}: its name is not Unicode", path.display())
}

fn has_wildcard(name: &OsStr) -> bool {
    let name = name.as_encoded_bytes();
    name.iter().any(|byte| b"*?[".contains(byte))
}

fn names(path: &Path) -> Option<String> {
    let names: Option<Vec<_>> = path.iter().map(|name| name.to_str()).collect();
    names.map(|names| names.join("/"))
}

fn without_dots(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => go_up(&mut clean),
            _ => clean.push(part),
        }
    }
    clean
}

/// Stays at the root, as the system does.
fn go_up(path: &mut PathBuf) {
    path.pop();
}
