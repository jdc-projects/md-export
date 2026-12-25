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

pub(crate) struct Pipes {
    pub(crate) stdin: Option<ChildStdin>,
    pub(crate) stdout: Option<ChildStdout>,
    pub(crate) stderr: Option<ChildStderr>,
}
