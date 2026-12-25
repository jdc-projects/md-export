use std::{
    io::{Error, Result, Write},
    os::unix::process::CommandExt,
    process::{Child, Command, ExitStatus, Stdio},
};

use super::Pipes;

pub(crate) struct Running {
    group: Group,
    plugin: Child,
}

impl Running {
    pub(crate) fn start(mut command: Command) -> Result<Self> {
        let group = Group::start()
            .map_err(|error| Error::new(error.kind(), format!("/bin/sh: {error}")))?;
        let plugin = command.process_group(group.id()?).spawn()?;
        Ok(Self { group, plugin })
    }

    pub(crate) fn pipes(&mut self) -> Pipes {
        Pipes {
            stdin: self.plugin.stdin.take(),
            stdout: self.plugin.stdout.take(),
            stderr: self.plugin.stderr.take(),
        }
    }

    /// How the plugin ended, if it has, whether or not what it started has.
    pub(crate) fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        self.plugin.try_wait()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.group.stop();
        let _ = self.plugin.kill(); // in case it left the group
        let _ = self.plugin.wait();
    }
}

/// A process group led by a shell, which kills all of it, itself included, when told to or when this program is gone.
struct Group(Child);

impl Group {
    fn start() -> Result<Self> {
        // It ignores what a plugin may send to its whole group.
        let shell = Command::new("/bin/sh")
            .args(["-c", "trap '' HUP INT TERM; read _; kill -9 0"])
            .env_clear()
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self(shell))
    }

    fn id(&self) -> Result<i32> {
        self.0.id().try_into().map_err(Error::other)
    }

    fn stop(&mut self) {
        // Closing it alone may not do, as a program started at the same moment can have a copy.
        if let Some(mut stdin) = self.0.stdin.take() {
            let _ = stdin.write_all(b"\n");
        }
        let _ = self.0.wait();
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        self.stop();
    }
}
