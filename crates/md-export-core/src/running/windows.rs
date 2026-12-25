use std::{
    io::Result,
    process::{Command, ExitStatus},
};

use process_wrap::std::{ChildWrapper, CommandWrap, JobObject, KillOnDrop};

use super::Pipes;

/// A job object, which Windows closes with this program, stopping everything in it.
pub(crate) struct Running(Box<dyn ChildWrapper>);

impl Running {
    pub(crate) fn start(command: Command) -> Result<Self> {
        let mut command = CommandWrap::from(command);
        command.wrap(KillOnDrop).wrap(JobObject);
        command.spawn().map(Self)
    }

    pub(crate) fn pipes(&mut self) -> Pipes {
        Pipes {
            stdin: self.0.stdin().take(),
            stdout: self.0.stdout().take(),
            stderr: self.0.stderr().take(),
        }
    }

    /// How the plugin ended, if it has, whether or not what it started has.
    pub(crate) fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        // The job itself would wait for all of it.
        self.0.inner_mut().try_wait()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}
