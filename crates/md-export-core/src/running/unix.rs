use std::{
    io::{Error, Result},
    os::unix::process::CommandExt,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::Duration,
};

use rustix::process::{Pid, Signal, kill_process_group};

use super::Pipes;

/// Leads the group, and kills it once this program is gone and has closed the pipe. It ignores what the terminal, or a
/// plugin, may send to the whole group. As on macOS a program that is just starting can escape, it tries again
/// until none is left, from a group of its own if the shell can.
const LEADER: &str = "
trap '' HUP INT QUIT TERM TSTP TTIN TTOU
read _
set -m
{ i=0; while [ $i -lt 1000 ] && kill -9 -$$; do i=$((i + 1)); done; } &
wait
";
/// How often to kill the group: once is enough on Linux, where it also never fails before the leader is waited for.
const TRIES: usize = if cfg!(target_os = "linux") { 1 } else { 1000 };

pub(crate) struct Running {
    plugin: Child,
    _group: Group,
}

impl Running {
    pub(crate) fn start(mut command: Command) -> Result<Self> {
        let group = Group::start()
            .map_err(|error| Error::new(error.kind(), format!("/bin/sh: {error}")))?;
        let plugin = command.process_group(group.id()?).spawn()?;
        Ok(Self {
            plugin,
            _group: group,
        })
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
        let _ = self.plugin.kill(); // in case it left the group
        let _ = self.plugin.wait();
    }
}

/// A process group, which its leader keeps from being used again until that is waited for.
struct Group(Child);

impl Group {
    fn start() -> Result<Self> {
        let leader = Command::new("/bin/sh")
            .args(["-c", LEADER])
            .env_clear()
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self(leader))
    }

    fn id(&self) -> Result<i32> {
        self.0.id().try_into().map_err(Error::other)
    }
}

impl Drop for Group {
    /// Not left to the leader, which a plugin may have stopped or killed.
    fn drop(&mut self) {
        let id = Pid::from_child(&self.0);
        for _ in 0..TRIES {
            if kill_process_group(id, Signal::KILL).is_err() {
                break;
            }
            thread::sleep(Duration::from_micros(100));
        }
        let _ = self.0.wait();
    }
}
