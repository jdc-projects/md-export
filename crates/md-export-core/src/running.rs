//! A plugin that is running, with whatever it has started. Dropping it stops all of that, as does the end of this
//! program, even if something kills it.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::process::{ChildStderr, ChildStdin, ChildStdout};

#[cfg(unix)]
pub(crate) use unix::Running;
#[cfg(windows)]
pub(crate) use windows::Running;

/// A program that converts documents must call this before anything else, as on macOS and Linux it is started again for
/// each plugin, to stop whatever that leaves behind. It then does not return.
///
/// As the first program of a container, it also makes SIGHUP, SIGINT and SIGTERM end this one at once.
pub fn lead_if_asked() {
    #[cfg(unix)]
    unix::lead_if_asked();
}

pub(crate) struct Pipes {
    pub(crate) stdin: Option<ChildStdin>,
    pub(crate) stdout: Option<ChildStdout>,
    pub(crate) stderr: Option<ChildStderr>,
}
