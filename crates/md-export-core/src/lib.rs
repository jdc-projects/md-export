//! Converts Markdown documents. Never prints, exits, or reads arguments, the environment or the clock.

mod files;
mod images;
mod parse;
mod svg;

use std::fmt;

pub use files::{Directory, FileError, Files};
pub use images::{Assets, load as load_images};
pub use parse::{Document, Metadata, parse};

/// Something the reader of the output should know about, that did not stop the conversion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        f.write_str(&self.message)
    }
}

/// Why a document could not be converted.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("line {line}: {message}")]
    Document { line: usize, message: String },
}
