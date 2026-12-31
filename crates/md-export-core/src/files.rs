use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

/// How a document reaches the files it names.
pub trait Files {
    /// Reads the file at `path`, as the document wrote it.
    ///
    /// # Errors
    /// If the document may not read it, or it cannot be read.
    fn read(&self, path: &str) -> Result<Vec<u8>, FileError>;
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("not found")]
    Missing,
    #[error("outside the image root")]
    Outside,
    #[error("{0}")]
    Unreadable(io::Error),
}

/// Files below one directory, wherever symbolic links lead.
#[derive(Debug)]
pub struct Directory {
    root: PathBuf,
    base: PathBuf,
}

impl Directory {
    /// Paths are relative to `base`, and may not leave `root`.
    ///
    /// # Errors
    /// If `root` does not exist.
    pub fn new(root: &Path, base: &Path) -> io::Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
            base: base.into(),
        })
    }
}

impl Directory {
    /// Where the file at `path` is or would be, unless that is on another computer.
    #[must_use]
    pub fn place(&self, path: &str) -> Option<PathBuf> {
        (!is_network(path)).then(|| self.base.join(path))
    }
}

/// Hears of each file of a design or plugin before it is read, or looked for.
#[derive(Clone, Default)]
pub struct Listener(Option<Arc<Hear>>);

type Hear = dyn Fn(&Path) + Send + Sync;

impl Listener {
    pub fn new(hear: impl Fn(&Path) + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(hear)))
    }

    pub fn tell(&self, path: &Path) {
        if let Some(hear) = &self.0 {
            hear(path);
        }
    }
}

impl fmt::Debug for Listener {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str("Listener")
    }
}

impl Files for Directory {
    fn read(&self, path: &str) -> Result<Vec<u8>, FileError> {
        let place = self.place(path).ok_or(FileError::Outside)?;
        let error = |error: io::Error| match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => FileError::Missing,
            _ => FileError::Unreadable(error),
        };
        let path = place.canonicalize().map_err(error)?;
        if !path.starts_with(&self.root) {
            return Err(FileError::Outside);
        }
        // Reading a pipe or device could wait forever.
        if !path.is_file() {
            return Err(FileError::Missing);
        }
        fs::read(path).map_err(error)
    }
}

/// On Windows, even looking for such a file sends the user's credentials to the server it names.
pub(crate) fn is_network(path: &str) -> bool {
    // `\\server`, `\\?\UNC\server` and `\??\UNC\server`, with either slash.
    let mut start = path.chars();
    matches!(start.next(), Some('/' | '\\')) && matches!(start.next(), Some('/' | '\\' | '?'))
}
