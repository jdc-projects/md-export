//! Nothing that a plugin starts goes on after it has ended, or after md-export has, also if several run at the same time.

use std::{
    env,
    error::Error,
    fs,
    io::{ErrorKind, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

type Result = std::result::Result<(), Box<dyn Error>>;

/// Only a failure takes this long.
const PATIENCE: Duration = Duration::from_secs(60);

/// It and the program it starts each connect to the test, which can then tell when they are gone. When the test writes
/// to it, it ends, or stops as if it had asked something in the terminal. The other takes no notice.
const PLUGIN: &str = r#"
const net = require("net");
const connect = () => net.connect(process.env.TEST_PORT, "127.0.0.1");
if (process.argv[2]) {
  connect().resume();
} else {
  require("child_process").spawn(process.execPath, [__filename, "other"], { stdio: "inherit" });
  connect().on("data", (data) => {
    if (String(data) === "end") process.exit(1);
    process.kill(0, "SIGSTOP");
  });
}
"#;

const MANIFEST: &str = "
contract: 1
name: busy
kind: transform
command: [node, plugin.cjs]
match: [{ type: code, lang: x }]
";

struct Busy {
    md_export: Child,
    connections: Vec<TcpStream>,
    #[cfg_attr(windows, expect(dead_code, reason = "only kept"))]
    folder: TempDir,
}

impl Busy {
    /// Returns once the plugin and the program it started are both running, for each of two documents.
    fn start(timeout: &str) -> std::result::Result<Self, Box<dyn Error>> {
        let binary =
            env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
        // On the disk that has the program, so that it can be linked.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
        #[cfg(unix)]
        let binary = own_copy(binary.as_ref(), folder.path())?;
        let config = format!(
            "{{ version: 1, plugins: {{ busy: {{ path: ., timeout: {timeout} }} }}, jobs: {{ all: {{ files: ['*.md'], output: a.zip }} }} }}"
        );
        for (name, text) in [
            ("a.md", "```x\na\n```\n"),
            ("b.md", "```x\nb\n```\n"),
            ("config.yaml", &config),
            ("md-export-plugin.yaml", MANIFEST),
            ("plugin.cjs", PLUGIN),
        ] {
            fs::write(folder.path().join(name), text)?;
        }
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let md_export = Command::new(binary)
            .args(["run", "all", "--config", "config.yaml"])
            .current_dir(folder.path())
            .env("TEST_PORT", listener.local_addr()?.port().to_string())
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut busy = Self {
            md_export,
            connections: vec![],
            folder,
        };
        let start = Instant::now();
        let at_once = thread::available_parallelism()?.get().min(2);
        while busy.connections.len() < 2 * at_once {
            match listener.accept() {
                Ok((connection, _)) => {
                    // Now, as macOS refuses it once the other end was cut off.
                    connection.set_read_timeout(Some(PATIENCE))?;
                    busy.connections.push(connection);
                }
                Err(error) if error.kind() != ErrorKind::WouldBlock => return Err(error.into()),
                Err(_) if start.elapsed() > PATIENCE => return Err("the plugin never ran".into()),
                Err(_) => thread::sleep(Duration::from_millis(10)),
            }
        }
        Ok(busy)
    }

    /// md-export must have said `error`, or nothing if that is empty.
    fn check_all_gone(mut self, error: &str) -> Result {
        for connection in &mut self.connections {
            connection.set_nonblocking(false)?;
            // The other errors are how Windows says that a program was stopped.
            match connection.read(&mut [0]) {
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    return Err("a program is still running".into());
                }
                _ => {}
            }
        }
        let start = Instant::now();
        while self.md_export.try_wait()?.is_none() {
            if start.elapsed() > PATIENCE {
                return Err("md-export is still running".into());
            }
            thread::sleep(Duration::from_millis(10));
        }
        let mut said = String::new();
        if let Some(mut stderr) = self.md_export.stderr.take() {
            stderr.read_to_string(&mut said)?;
        }
        if said.contains(error) && said.is_empty() == error.is_empty() {
            Ok(())
        } else {
            Err(format!("md-export said {said:?}, not {error:?}").into())
        }
    }

    fn write(&mut self, text: &str) -> Result {
        for connection in &mut self.connections {
            connection.write_all(text.as_bytes())?;
        }
        Ok(())
    }
}

/// A program that a test can replace, with what belongs beside it.
#[cfg(unix)]
fn own_copy(
    binary: &std::path::Path,
    folder: &std::path::Path,
) -> std::io::Result<std::path::PathBuf> {
    for entry in fs::read_dir(binary.parent().unwrap_or(folder))? {
        let entry = entry?;
        let to = folder.join(entry.file_name());
        if entry.path() == binary {
            md_export_tests::place_program(binary, &to)?;
        } else {
            std::os::unix::fs::symlink(entry.path(), to)?;
        }
    }
    Ok(folder.join("md-export"))
}

impl Drop for Busy {
    fn drop(&mut self) {
        let _ = self.md_export.kill();
        let _ = self.md_export.wait();
    }
}

#[test]
fn after_the_time_limit() -> Result {
    Busy::start("15s")?.check_all_gone("busy: took longer than 15s")
}

#[test]
fn after_the_plugin_has_ended() -> Result {
    let mut busy = Busy::start("10m")?;
    busy.write("end")?;
    busy.check_all_gone("busy: failed (exit ")
}

/// The time limit still holds, though the plugin has stopped everything in its group.
#[cfg(unix)]
#[test]
fn after_everything_was_stopped() -> Result {
    let mut busy = Busy::start("15s")?;
    busy.write("stop")?;
    busy.check_all_gone("busy: took longer than 15s")
}

#[test]
fn after_md_export_is_killed() -> Result {
    let mut busy = Busy::start("10m")?;
    busy.md_export.kill()?;
    busy.check_all_gone("")
}

/// On Windows, md-export ends at Ctrl-C as it does when killed.
#[cfg(unix)]
#[test]
fn after_ctrl_c() -> Result {
    let busy = Busy::start("10m")?;
    let id = busy.md_export.id().to_string();
    let status = Command::new("kill").args(["-INT", &id]).status()?;
    assert!(status.success());
    busy.check_all_gone("")
}

/// As an update in place does, from which another version may come that would not stop anything.
#[cfg(unix)]
#[test]
fn after_the_program_was_replaced() -> Result {
    let mut busy = Busy::start("10m")?;
    let new = busy.folder.path().join("new");
    fs::copy("/bin/echo", &new)?;
    fs::rename(new, busy.folder.path().join("md-export"))?;
    busy.md_export.kill()?;
    busy.check_all_gone("")
}
