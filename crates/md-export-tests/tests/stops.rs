//! Nothing that a plugin starts goes on after it has ended, or after md-export has.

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

/// It and the program it starts each connect to the test, which can then tell when they are gone. It ends when the
/// test writes to it, and the other does not.
const PLUGIN: &str = r#"
const net = require("net");
const connect = () => net.connect(process.env.TEST_PORT, "127.0.0.1");
if (process.argv[2]) {
  connect().resume();
} else {
  require("child_process").spawn(process.execPath, [__filename, "other"], { stdio: "inherit" });
  connect().on("data", () => process.exit(1));
}
"#;

const MANIFEST: &str = "
contract: 1
name: busy
kind: transform
command: [node, plugin.js]
match: [{ type: code, lang: x }]
";

struct Busy {
    md_export: Child,
    connections: Vec<TcpStream>,
    _folder: TempDir,
}

impl Busy {
    /// Returns once the plugin and the program it started are both running.
    fn start(timeout: &str) -> std::result::Result<Self, Box<dyn Error>> {
        let binary =
            env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
        let folder = tempfile::tempdir()?;
        let config =
            format!("{{ version: 1, plugins: {{ busy: {{ path: ., timeout: {timeout} }} }} }}");
        for (name, text) in [
            ("page.md", "```x\na\n```\n"),
            ("config.yaml", &config),
            ("md-export-plugin.yaml", MANIFEST),
            ("plugin.js", PLUGIN),
        ] {
            fs::write(folder.path().join(name), text)?;
        }
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let md_export = Command::new(binary)
            .args(["convert", "page.md", "--config", "config.yaml"])
            .current_dir(folder.path())
            .env("TEST_PORT", listener.local_addr()?.port().to_string())
            .stdin(Stdio::null())
            .spawn()?;
        let mut busy = Self {
            md_export,
            connections: vec![],
            _folder: folder,
        };
        let start = Instant::now();
        while busy.connections.len() < 2 {
            match listener.accept() {
                Ok((connection, _)) => busy.connections.push(connection),
                Err(error) if error.kind() != ErrorKind::WouldBlock => return Err(error.into()),
                Err(_) if start.elapsed() > PATIENCE => return Err("the plugin never ran".into()),
                Err(_) => thread::sleep(Duration::from_millis(10)),
            }
        }
        Ok(busy)
    }

    fn check_all_gone(mut self) -> Result {
        for connection in &mut self.connections {
            connection.set_nonblocking(false)?;
            connection.set_read_timeout(Some(PATIENCE))?;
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
        self.md_export.wait()?;
        Ok(())
    }
}

#[test]
fn after_the_time_limit() -> Result {
    Busy::start("15s")?.check_all_gone()
}

#[test]
fn after_the_plugin_has_ended() -> Result {
    let mut busy = Busy::start("10m")?;
    for connection in &mut busy.connections {
        connection.write_all(b"end")?;
    }
    busy.check_all_gone()
}

#[test]
fn after_md_export_is_killed() -> Result {
    let mut busy = Busy::start("10m")?;
    busy.md_export.kill()?;
    busy.check_all_gone()
}

/// On Windows, md-export ends at Ctrl-C as it does when killed.
#[cfg(unix)]
#[test]
fn after_ctrl_c() -> Result {
    let busy = Busy::start("10m")?;
    let id = busy.md_export.id().to_string();
    let status = Command::new("kill").args(["-INT", &id]).status()?;
    assert!(status.success());
    busy.check_all_gone()
}
