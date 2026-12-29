use std::{
    env,
    io::{self, Error, Result},
    os::unix::process::CommandExt,
    process::{Child, Command, ExitStatus, Stdio, exit},
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use rustix::process::{Pid, Signal, kill_process_group};

use super::Pipes;

/// The first argument of this program when it is to lead a group, and when it is to end the one that comes next.
const LEAD: &str = "--lead-plugins";
const END: &str = "--end-plugins";
/// Whether this program calls [`lead_if_asked`].
static CAN_LEAD: AtomicBool = AtomicBool::new(false);
/// Held while programs start, as on macOS one could otherwise inherit the pipes of another that starts at the same moment, and
/// so keep them open.
static STARTING: Mutex<()> = Mutex::new(());
/// How often to kill the group: once is enough on Linux, where it also never fails before the leader is waited for.
const TRIES: usize = if cfg!(target_os = "linux") { 1 } else { 1000 };

pub(crate) struct Running {
    plugin: Child,
    _group: Group,
}

impl Running {
    pub(crate) fn start(mut command: Command) -> Result<Self> {
        let _alone = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
        let group = Group::start()
            .map_err(|error| Error::new(error.kind(), format!("its group: {error}")))?;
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

/// Does what this program was started for, if that was by [`Group`].
pub(crate) fn lead_if_asked() {
    CAN_LEAD.store(true, Ordering::Relaxed);
    let mut args = env::args_os().skip(1);
    let job = args.next();
    if job.as_deref() == Some(LEAD.as_ref()) {
        lead();
    } else if job.as_deref() == Some(END.as_ref()) {
        let id = args.next().and_then(|id| id.to_str()?.parse().ok());
        let id = id.filter(|id| *id > 1); // the others mean far more than a group
        if let Some(id) = id.and_then(Pid::from_raw) {
            end(id);
        }
        exit(0);
    }
    if std::process::id() == 1 {
        stop_when_told();
    }
}

/// As the first program of a container, which gets no signal that it does not ask for. All others in there end with it.
fn stop_when_told() {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    for signal in [SIGHUP, SIGINT, SIGTERM] {
        let always = Arc::new(AtomicBool::new(true));
        let _ = signal_hook::flag::register_conditional_shutdown(signal, 128 + signal, always);
    }
}

/// Kills the group once the program that started it is gone, and has so closed the pipe.
fn lead() -> ! {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGTSTP, SIGTTIN, SIGTTOU};
    // Takes no notice of what the terminal, or a plugin, may send to the whole group.
    for signal in [SIGHUP, SIGINT, SIGQUIT, SIGTERM, SIGTSTP, SIGTTIN, SIGTTOU] {
        let _ = signal_hook::flag::register(signal, Arc::default());
    }
    let _ = io::copy(&mut io::stdin(), &mut io::sink());
    // From a group of its own, as it may have to try again.
    let id = std::process::id().to_string();
    let _ =
        this_program().and_then(|mut program| program.args([END, &id]).process_group(0).status());
    // Only gets here if that did not work, such as when another version is now in this one's place.
    let _ = kill_process_group(rustix::process::getpid(), Signal::KILL);
    exit(1)
}

/// As on macOS a program that is just starting can escape, it tries again until none is left.
fn end(id: Pid) {
    for _ in 0..1000 {
        if kill_process_group(id, Signal::KILL).is_err() {
            break;
        }
    }
}

fn this_program() -> Result<Command> {
    // On Linux, this is still the same program after something replaced or deleted its file.
    let path = if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        env::current_exe()?
    };
    let mut program = Command::new(path);
    program
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(program)
}

/// A process group, which its leader keeps from being used again until that is waited for.
struct Group(Child);

impl Group {
    fn start() -> Result<Self> {
        // Or it would start itself as an ordinary run, which would do the same, without end.
        if !CAN_LEAD.load(Ordering::Relaxed) {
            return Err(Error::other("this program did not call lead_if_asked"));
        }
        let leader = this_program()?
            .arg(LEAD)
            .process_group(0)
            .stdin(Stdio::piped())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_cannot_lead_starts_nothing() {
        let error = Running::start(Command::new("true")).err().unwrap();
        assert!(error.to_string().contains("lead_if_asked"), "{error}");
    }
}
