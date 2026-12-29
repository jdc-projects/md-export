//! What people see in a terminal, and scripts do not.
#![cfg(unix)]

use std::{
    env,
    error::Error,
    ffi::OsString,
    fs,
    io::Read,
    path::Path,
    process::{Child, Command, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use rustix::{
    process::{Pid, Signal, kill_process},
    pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt},
    termios::{Winsize, tcsetwinsize},
};
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Only a failure takes this long.
const PATIENCE: Duration = Duration::from_secs(60);

/// Takes half a second more than it takes to show progress.
const PLUGIN: &str = r#"
const { nodes } = JSON.parse(require("fs").readFileSync(0, "utf8"));
const replacements = nodes.map(({ id }) => ({ id, nodes: [] }));
const time = nodes[0].node.value === "slower" ? 1500 : 1000;
setTimeout(() => console.log(JSON.stringify({ contract: 1, replacements })), time);
"#;
const MANIFEST: &str = "
contract: 1
name: slow
kind: transform
command: [node, plugin.cjs]
match: [{ type: code, lang: slow }]
";
const CONFIG: &str = "
version: 1
plugins: { slow: { path: . } }
jobs:
  pages: { files: ['*.md'], output: out, mode: files, format: html }
  book: { files: [a.md, b.md], output: book.html, mode: combined }
";
const SLOW: &str = "```slow\nx\n```\n";

fn folder() -> Result<TempDir> {
    let folder = tempfile::tempdir()?;
    for (name, text) in [
        ("config.yaml", CONFIG),
        ("md-export-plugin.yaml", MANIFEST),
        ("plugin.cjs", PLUGIN),
        ("a.md", "A\n"),
        ("b.md", "<u>B\n"),
        ("c.md", SLOW),
    ] {
        fs::write(folder.path().join(name), text)?;
    }
    Ok(folder)
}

/// md-export in a terminal of this width, for everything that is not its stdout.
struct Terminal {
    program: Child,
    screen: JoinHandle<Vec<u8>>,
}

fn start(folder: &Path, columns: u16, args: &[&str]) -> Result<Terminal> {
    let mut program = Command::new(binary()?);
    program.args(args);
    start_as(program, folder, columns)
}

fn binary() -> Result<OsString> {
    Ok(env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?)
}

fn start_as(mut program: Command, folder: &Path, columns: u16) -> Result<Terminal> {
    let ours = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
    grantpt(&ours)?;
    unlockpt(&ours)?;
    let name = ptsname(&ours, vec![])?;
    let theirs = fs::File::options()
        .read(true)
        .write(true)
        .open(name.to_str()?)?;
    let size = Winsize {
        ws_row: 24,
        ws_col: columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(&theirs, size)?;
    let program = program
        .current_dir(folder)
        .env("TERM", "xterm")
        .env("HOME", folder)
        .env("XDG_CONFIG_HOME", folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(theirs)
        .spawn()?;
    let screen = thread::spawn(move || {
        let mut ours = fs::File::from(ours);
        let mut all = vec![];
        let mut chunk = [0; 4096];
        // Linux ends it with an error.
        while let Ok(length @ 1..) = ours.read(&mut chunk) {
            all.extend_from_slice(&chunk[..length]);
        }
        all
    });
    Ok(Terminal { program, screen })
}

impl Terminal {
    /// Does what Ctrl-C does, once progress shows.
    fn interrupt(self) -> Result<Self> {
        thread::sleep(Duration::from_millis(800));
        let id = i32::try_from(self.program.id())?;
        kill_process(Pid::from_raw(id).ok_or("no process")?, Signal::INT)?;
        Ok(self)
    }

    /// Its exit code, stdout, and all that it wrote to the terminal.
    fn end(mut self) -> Result<(Option<i32>, String, String)> {
        let start = Instant::now();
        while self.program.try_wait()?.is_none() {
            if start.elapsed() > PATIENCE {
                self.program.kill()?;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let output = self.program.wait_with_output()?;
        let screen = self.screen.join().map_err(|_| "cannot read the terminal")?;
        Ok((
            output.status.code(),
            String::from_utf8(output.stdout)?,
            String::from_utf8(screen)?,
        ))
    }
}

/// What is left on the screen, in lines, once all of it was written.
fn left(written: &str) -> Vec<String> {
    let line = |line: &str| {
        let mut shown: Vec<char> = vec![];
        for part in line.split('\r') {
            let part: Vec<_> = part.chars().collect();
            let rest = shown.split_off(part.len().min(shown.len()));
            shown = [part, rest].concat();
        }
        String::from_iter(shown).trim_end().to_owned()
    };
    let lines = written.replace("\r\n", "\n");
    lines.lines().map(line).collect()
}

/// Without how long it took.
fn timeless(lines: &[String]) -> Vec<String> {
    let words = |line: &String| {
        let words = line.split(' ').map(|word| {
            let is_time = word.parse::<f64>().is_ok() && word.contains('.');
            if is_time { "T" } else { word }
        });
        words.collect::<Vec<_>>().join(" ")
    };
    lines.iter().map(words).collect()
}

#[test]
fn short_work_only_says_what_it_made() -> Result {
    let folder = folder()?;
    let args = ["convert", "b.md", "--config", "config.yaml", "-o", "b.html"];
    let (code, stdout, screen) = start(folder.path(), 80, &args)?.end()?;
    assert_eq!((code, stdout.as_str()), (Some(0), ""), "{screen}");
    let lines = timeless(&left(&screen));
    assert_eq!(lines.len(), 2, "{screen}");
    assert!(
        lines[0].trim_start().starts_with("WARN b.md: line 1"),
        "{screen}"
    );
    assert_eq!(lines[1], "Converted b.md to b.html in T s, with 1 warning");
    assert!(!screen.contains("Converting"), "{screen}");

    for (args, code) in [
        (&["convert", "a.md", "-o", "-", "--format", "html"][..], 0),
        (&["convert", "a.md", "-o", "a.html", "--quiet"], 0),
    ] {
        let (found, _, screen) = start(folder.path(), 80, args)?.end()?;
        assert_eq!((found, screen.as_str()), (Some(code), ""), "{args:?}");
    }
    Ok(())
}

#[test]
fn long_work_shows_how_far_it_is() -> Result {
    let folder = folder()?;
    for (columns, expected) in [
        (80, "Converting  ████████████████░░░░  4 of 5  c.md"),
        (30, "Converting 4 of 5  c.md"),
        (12, "Converting "),
    ] {
        let (code, stdout, screen) =
            start(folder.path(), columns, &["--config", "config.yaml"])?.end()?;
        assert_eq!((code, stdout.as_str()), (Some(0), ""), "{screen}");
        assert!(screen.contains(&format!("\r{expected}")), "{screen}");
        let longest = screen
            .split(['\r', '\n'])
            .filter(|line| line.contains("Converting"))
            .map(|line| line.trim_end().chars().count());
        assert!(longest.max() < Some(columns.into()), "{screen}");
        let lines = timeless(&left(&screen));
        let end = [
            "  pages: 3 files in out/",
            "  book: 2 files to book.html",
            "Converted 5 files in 2 jobs in T s, with 2 warnings",
        ];
        assert_eq!(lines[lines.len() - 3..], end, "{screen}");
        assert_eq!(lines.len(), 5, "{screen}"); // and a warning of each job
    }
    let args = ["convert", "c.md", "--config", "config.yaml"];
    let (_, _, screen) = start(folder.path(), 80, &args)?.end()?;
    assert!(screen.contains("\rConverting for 0 s  c.md"), "{screen}");
    assert_eq!(timeless(&left(&screen)), ["Converted c.md to c.pdf in T s"]);
    Ok(())
}

#[test]
fn nothing_is_left_of_a_longer_name() -> Result {
    let folder = tempfile::tempdir()?;
    let slower = SLOW.replace('x', "slower");
    for (name, text) in [
        ("md-export-plugin.yaml", MANIFEST),
        ("plugin.cjs", PLUGIN),
        (
            "config.yaml",
            CONFIG.split("  book:").next().unwrap_or_default(),
        ),
        ("a-long-plain-ascii-name-of-a-document.md", SLOW),
        (
            "z\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}.md",
            &slower,
        ),
    ] {
        fs::write(folder.path().join(name), text)?;
    }
    let (_, _, screen) = start(folder.path(), 80, &["--config", "config.yaml"])?.end()?;
    assert!(screen.contains("1 of 2  z\u{e9}"), "{screen}");
    let end = "Converted 2 files in T s, in out/";
    assert_eq!(timeless(&left(&screen)), [end], "{screen}");
    Ok(())
}

#[test]
fn a_job_that_runs_again_and_files_that_fail_count() -> Result {
    let folder = folder()?;
    let config = "
version: 1
plugins: { slow: { path: . } }
jobs:
  first: { files: [a.md], output: made, mode: files, format: html }
  again: { files: ['made/*.html', c.md], output: out, mode: files, format: html }
  last: { files: [d.md], output: last, mode: files, format: html }
";
    fs::write(folder.path().join("again.yaml"), config)?;
    fs::create_dir(folder.path().join("made"))?;
    fs::write(folder.path().join("made/old.html"), "")?;
    fs::write(folder.path().join("d.md"), SLOW.replace('x', "slower"))?;
    let (_, _, screen) = start(folder.path(), 80, &["--config", "again.yaml"])?.end()?;
    // `again` has two files at first, and three when it runs again.
    assert!(screen.contains("6 of 7  d.md"), "{screen}");
    fs::remove_file(folder.path().join("d.md"))?;

    fs::write(folder.path().join("a.md"), b"\xff")?;
    let args = ["run", "pages", "--config", "config.yaml"];
    let (_, _, screen) = start(folder.path(), 80, &args)?.end()?;
    assert!(screen.contains("2 of 3  c.md"), "{screen}");
    Ok(())
}

#[test]
fn a_failure_or_ctrl_c_leaves_no_progress() -> Result {
    let folder = folder()?;
    fs::write(folder.path().join("a.md"), "![](gone.png)\n")?;
    let args = ["run", "pages", "--config", "config.yaml"];
    let (code, _, screen) = start(folder.path(), 80, &args)?.end()?;
    assert_eq!(code, Some(1), "{screen}");
    let lines = left(&screen);
    assert!(
        lines[0].trim_start().starts_with("ERROR a.md: line 1"),
        "{screen}"
    );
    assert!(
        lines[1].trim_start().starts_with("WARN b.md: line 1"),
        "{screen}"
    );
    let end = "ERROR pages: nothing written, as 1 of 3 documents failed";
    assert_eq!((lines.len(), lines[2].trim_start()), (3, end), "{screen}");

    let args = ["convert", "c.md", "--config", "config.yaml"];
    let terminal = start(folder.path(), 80, &args)?;
    let (code, _, screen) = terminal.interrupt()?.end()?;
    assert_eq!(code, None, "{screen}"); // ended by the signal, as the shell must know
    assert_eq!(left(&screen).concat(), "", "{screen}");
    Ok(())
}

#[test]
fn a_script_can_have_it_ignore_ctrl_c() -> Result {
    let folder = folder()?;
    let mut program = Command::new("sh");
    program.args(["-c", "trap '' INT; exec \"$0\" \"$@\""]);
    program.arg(binary()?);
    program.args(["convert", "c.md", "--config", "config.yaml"]);
    let terminal = start_as(program, folder.path(), 80)?;
    let (code, _, screen) = terminal.interrupt()?.end()?;
    assert_eq!(code, Some(0), "{screen}");
    assert!(screen.contains("Converting"), "{screen}");
    assert_eq!(timeless(&left(&screen)), ["Converted c.md to c.pdf in T s"]);
    Ok(())
}
