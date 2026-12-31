//! What people see in a terminal, and scripts do not.

use std::{
    env,
    error::Error,
    ffi::OsString,
    fs,
    io::{Read, Write},
    num::NonZero,
    path::{MAIN_SEPARATOR, Path},
    sync::{Arc, Mutex, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, ExitStatus, MasterPty, PtySize, native_pty_system};
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Only a failure takes this long.
const PATIENCE: Duration = Duration::from_secs(60);

/// Takes half a second more than it takes to show progress, or if told to be `slower`, until there is a file `go`.
const PLUGIN: &str = r#"
const { nodes } = JSON.parse(require("fs").readFileSync(0, "utf8"));
const replacements = nodes.map(({ id }) => ({ id, nodes: [] }));
const { existsSync, writeFileSync } = require("fs");
const end = () => {
  if (nodes[0].node.value === "slower" && !existsSync(`${__dirname}/go`)) return setTimeout(end, 20);
  writeFileSync(`${__dirname}/ended`, "");
  console.log(JSON.stringify({ contract: 1, replacements }));
};
setTimeout(end, 1000);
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

/// Enough that nothing scrolls away.
const ROWS: u16 = 100;

/// md-export in a terminal.
struct Terminal {
    program: Box<dyn Child + Send + Sync>,
    shown: Arc<Mutex<Shown>>,
    reader: JoinHandle<()>,
    /// Where keys go.
    keys: Box<dyn Write + Send>,
    /// Without it, there is no more terminal.
    itself: Box<dyn MasterPty + Send>,
}

#[derive(Default)]
struct Shown {
    /// What is on the screen, in lines.
    now: Vec<String>,
    /// All that its last line has been.
    last: Vec<String>,
}

fn start(folder: &Path, columns: u16, args: &[&str]) -> Result<Terminal> {
    let mut program = CommandBuilder::new(binary()?);
    program.args(args);
    start_as(program, folder, columns)
}

fn binary() -> Result<OsString> {
    Ok(env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?)
}

fn start_as(program: CommandBuilder, folder: &Path, columns: u16) -> Result<Terminal> {
    start_in(program, folder, columns, "xterm")
}

fn start_in(
    mut program: CommandBuilder,
    folder: &Path,
    columns: u16,
    kind: &str,
) -> Result<Terminal> {
    let size = PtySize {
        rows: ROWS,
        cols: columns,
        ..PtySize::default()
    };
    let pair = native_pty_system().openpty(size)?;
    let mut keys = pair.master.take_writer()?;
    if cfg!(windows) {
        keys.write_all(b"\x1b[1;1R")?; // it asks where the cursor is, and waits for the answer
    }
    program.cwd(folder);
    program.env("TERM", kind);
    program.env("HOME", folder);
    program.env("XDG_CONFIG_HOME", folder);
    let mut output = pair.master.try_clone_reader()?;
    let size = [ROWS, columns].map(NonZero::new);
    let [Some(rows), Some(wide)] = size else {
        return Err("no size".into());
    };
    let shown = Arc::new(Mutex::new(Shown::default()));
    let own = Arc::clone(&shown);
    let reader = thread::spawn(move || {
        let mut parser = vt100::Parser::new(rows, wide, 0);
        let mut chunk = [0; 4096];
        // Linux ends it with an error.
        while let Ok(length @ 1..) = output.read(&mut chunk) {
            for byte in &chunk[..length] {
                parser.process(&[*byte]);
                let mut shown = own.lock().unwrap_or_else(PoisonError::into_inner);
                shown.take(&parser.screen().contents());
            }
        }
    });
    Ok(Terminal {
        program: pair.slave.spawn_command(program)?,
        shown,
        reader,
        keys,
        itself: pair.master,
    })
}

impl Terminal {
    /// Presses Ctrl-C, once progress shows.
    fn interrupt(self) -> Result<Self> {
        self.interrupt_at("Converting")
    }

    /// Presses Ctrl-C, once its last line has started so.
    fn interrupt_at(mut self, start: &str) -> Result<Self> {
        self.wait_for(|line| line.starts_with(start))?;
        self.keys.write_all(b"\x03")?;
        self.keys.flush()?;
        Ok(self)
    }

    /// Until its last line has been such.
    fn wait_for(&self, is_there: impl Fn(&str) -> bool) -> Result {
        let start = Instant::now();
        loop {
            let shown = self.shown.lock().map_err(|_| "cannot read it")?;
            if shown.last.iter().any(|line| is_there(line)) {
                return Ok(());
            }
            if start.elapsed() > PATIENCE {
                return Err(format!("does not show it: {:?}", shown.last).into());
            }
            drop(shown);
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn end(mut self) -> Result<(ExitStatus, Shown)> {
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.program.try_wait()? {
                break status;
            }
            if start.elapsed() > PATIENCE {
                self.program.kill()?;
                return Err("did not end".into());
            }
            thread::sleep(Duration::from_millis(10));
        };
        drop((self.keys, self.itself)); // Windows ends what it shows only then
        self.reader.join().map_err(|_| "cannot read the terminal")?;
        let shown = Arc::into_inner(self.shown).ok_or("still in use")?;
        Ok((status, shown.into_inner().map_err(|_| "cannot read it")?))
    }
}

impl Shown {
    fn take(&mut self, screen: &str) {
        self.now = screen
            .lines()
            .map(|line| line.trim_end().to_owned())
            .collect();
        let last = self.now.last().cloned().unwrap_or_default();
        if self.last.last() != Some(&last) {
            self.last.push(last);
        }
    }

    /// Whether its last line has started with this.
    fn had(&self, start: &str) -> bool {
        self.last.iter().any(|line| line.starts_with(start))
    }
}

/// Without how long it took, and with the `/` of other systems on Windows.
fn timeless(lines: &[String]) -> Vec<String> {
    let words = |line: &String| {
        let words = line.split(' ').map(|word| {
            let is_time = word.parse::<f64>().is_ok() && word.contains('.');
            if is_time { "T" } else { word }
        });
        words.collect::<Vec<_>>().join(" ")
    };
    lines
        .iter()
        .map(words)
        .map(|line| line.replace(MAIN_SEPARATOR, "/"))
        .collect()
}

#[test]
fn short_work_only_says_what_it_made() -> Result {
    let folder = folder()?;
    let args = ["convert", "b.md", "--config", "config.yaml", "-o", "b.html"];
    let (status, shown) = start(folder.path(), 80, &args)?.end()?;
    assert!(status.success(), "{:?}", shown.now);
    let lines = timeless(&shown.now);
    assert_eq!(lines.len(), 2, "{lines:?}");
    let warning = lines[0].trim_start();
    assert!(warning.starts_with("WARN b.md: line 1"), "{warning}");
    assert_eq!(lines[1], "Converted b.md to b.html in T s, with 1 warning");
    assert!(!shown.had("Converting"), "{:?}", shown.last);

    let quiet = ["convert", "a.md", "-o", "a.html", "--quiet"];
    let (status, shown) = start(folder.path(), 80, &quiet)?.end()?;
    assert_eq!(
        (status.success(), shown.now.concat()),
        (true, String::new())
    );

    // Its output goes elsewhere, so it says nothing of it.
    let shell: &[&str] = if cfg!(windows) {
        &["cmd", "/c"]
    } else {
        &[
            "sh",
            "-c",
            "exec \"$0\" convert a.md -o - --format html > page.html",
        ]
    };
    let mut program = CommandBuilder::new(shell[0]);
    program.args(&shell[1..]);
    program.arg(binary()?);
    if cfg!(windows) {
        program.args([
            "convert",
            "a.md",
            "-o",
            "-",
            "--format",
            "html",
            ">",
            "page.html",
        ]);
    }
    let (status, shown) = start_as(program, folder.path(), 80)?.end()?;
    assert_eq!(
        (status.success(), shown.now.concat()),
        (true, String::new())
    );
    assert!(fs::read_to_string(folder.path().join("page.html"))?.contains("<p>A</p>"));
    Ok(())
}

#[test]
fn long_work_shows_how_far_it_is() -> Result {
    let folder = folder()?;
    for (columns, expected) in [
        (80, "Converting  ████████████████░░░░  4 of 5  c.md"),
        (30, "Converting 4 of 5  c.md"),
        (12, "Converting"),
    ] {
        let (status, shown) = start(folder.path(), columns, &["--config", "config.yaml"])?.end()?;
        assert!(status.success(), "{:?}", shown.now);
        assert!(shown.had(expected), "{columns}: {:?}", shown.last);
        let progress = shown
            .last
            .iter()
            .filter(|line| line.starts_with("Converting"));
        let longest = progress.map(|line| line.chars().count()).max();
        assert!(
            longest < Some(columns.into()),
            "{columns}: {:?}",
            shown.last
        );
        let lines = timeless(&shown.now);
        assert_eq!(lines.len(), 5, "{columns}: {lines:?}"); // and a warning of each job
        let end = [
            "  pages: 3 files in out/",
            "  book: 2 files to book.html",
            "Converted 5 files in 2 jobs in T s, with 2 warnings",
        ];
        assert_eq!(lines[2..], end, "{columns}");
    }
    let args = ["convert", "c.md", "--config", "config.yaml"];
    let (_, shown) = start(folder.path(), 80, &args)?.end()?;
    assert!(shown.had("Converting for 0 s  c.md"), "{:?}", shown.last);
    assert_eq!(timeless(&shown.now), ["Converted c.md to c.pdf in T s"]);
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
    let terminal = start(folder.path(), 80, &["--config", "config.yaml"])?;
    terminal.wait_for(|line| {
        line.ends_with("1 of 2  z\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}.md")
    })?;
    fs::write(folder.path().join("go"), "")?;
    let (_, shown) = terminal.end()?;
    assert_eq!(timeless(&shown.now), ["Converted 2 files in T s, in out/"]);
    Ok(())
}

/// A line that is too long would go on in the next, of which something would be left.
#[test]
fn wide_characters_have_room() -> Result {
    let folder = tempfile::tempdir()?;
    let config = CONFIG.split("  book:").next().unwrap_or_default();
    let name = format!("{}.md", "\u{540d}".repeat(40));
    let slower = SLOW.replace('x', "slower");
    for (name, text) in [
        ("md-export-plugin.yaml", MANIFEST),
        ("plugin.cjs", PLUGIN),
        ("config.yaml", config),
        ("a.md", "A\n"),
        (&name, &slower),
    ] {
        fs::write(folder.path().join(name), text)?;
    }
    let terminal = start(folder.path(), 80, &["--config", "config.yaml"])?;
    terminal.wait_for(|line| line.ends_with("\u{540d}.md"))?;
    fs::write(folder.path().join("go"), "")?;
    let (_, shown) = terminal.end()?;
    assert_eq!(timeless(&shown.now), ["Converted 2 files in T s, in out/"]);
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
    let terminal = start(folder.path(), 80, &["--config", "again.yaml"])?;
    // `again` has two files at first, and three when it runs again.
    terminal.wait_for(|line| line.ends_with("6 of 7  d.md"))?;
    fs::write(folder.path().join("go"), "")?;
    terminal.end()?;
    fs::remove_file(folder.path().join("d.md"))?;

    fs::write(folder.path().join("a.md"), b"\xff")?;
    let args = ["run", "pages", "--config", "config.yaml"];
    let (_, shown) = start(folder.path(), 80, &args)?.end()?;
    let is_last = |line: &String| line.ends_with("2 of 3  c.md");
    assert!(shown.last.iter().any(is_last), "{:?}", shown.last);
    Ok(())
}

#[test]
fn a_failure_leaves_no_progress() -> Result {
    let folder = folder()?;
    fs::write(folder.path().join("a.md"), "![](gone.png)\n")?;
    let args = ["run", "pages", "--config", "config.yaml"];
    let (status, shown) = start(folder.path(), 80, &args)?.end()?;
    assert_eq!(status.exit_code(), 1, "{:?}", shown.now);
    let starts = [
        "ERROR a.md: line 1",
        "WARN b.md: line 1",
        "ERROR pages: nothing written, as 1 of 3 documents failed",
    ];
    assert_eq!(shown.now.len(), starts.len(), "{:?}", shown.now);
    for (line, start) in shown.now.iter().zip(starts) {
        assert!(line.trim_start().starts_with(start), "{line}");
    }
    Ok(())
}

/// Who asks for more gets lines that stay, and some terminals cannot take a line back.
#[test]
fn some_get_no_progress() -> Result {
    let folder = folder()?;
    for (more, term) in [(Some("-v"), "xterm"), (None, "dumb")] {
        let mut program = CommandBuilder::new(binary()?);
        program.args(["convert", "c.md", "--config", "config.yaml"]);
        program.args(more);
        let (status, shown) = start_in(program, folder.path(), 80, term)?.end()?;
        assert!(status.success(), "{:?}", shown.now);
        assert!(!shown.had("Converting"), "{:?}", shown.last);
    }
    Ok(())
}

/// The shell must know that Ctrl-C is why it ended.
fn check_stopped(status: &ExitStatus, shown: &Shown) {
    if cfg!(windows) {
        assert_eq!(status.exit_code(), 0xC000_013A, "{:?}", shown.now);
    } else {
        assert!(status.signal().is_some(), "{status:?}: {:?}", shown.now);
    }
}

#[test]
fn ctrl_c_ends_waiting_for_changes() -> Result {
    let folder = folder()?;
    let args = ["convert", "a.md", "-o", "a.html", "--watch"];
    let waiting = start(folder.path(), 80, &args)?;
    waiting.wait_for(|line| line.starts_with("Waiting"))?;
    thread::sleep(Duration::from_millis(1500));
    let (status, shown) = waiting.interrupt_at("Waiting")?.end()?;
    check_stopped(&status, &shown);
    assert!(
        !shown.had("Converting"),
        "nothing goes on: {:?}",
        shown.last
    );
    let lines = timeless(&shown.now);
    let expected = "Converted a.md to a.html in T s";
    assert_eq!(lines.first().map(String::as_str), Some(expected));
    let files = fs::read_dir(folder.path())?.count();
    assert_eq!(files, 7, "only the page is new");
    Ok(())
}

#[test]
fn ctrl_c_leaves_no_progress_and_no_plugin() -> Result {
    let folder = folder()?;
    let args = ["convert", "c.md", "--config", "config.yaml"];
    let (status, shown) = start(folder.path(), 80, &args)?.interrupt()?.end()?;
    check_stopped(&status, &shown);
    // Terminals show the keys themselves.
    let left = shown.now.concat().replace("^C", "");
    assert_eq!(left.trim(), "", "{:?}", shown.last);
    thread::sleep(Duration::from_millis(1500));
    assert!(!folder.path().join("ended").exists(), "the plugin went on");
    assert!(!folder.path().join("c.pdf").exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_script_can_have_it_ignore_ctrl_c() -> Result {
    let folder = folder()?;
    let mut program = CommandBuilder::new("sh");
    program.args(["-c", "trap '' INT; exec \"$0\" \"$@\""]);
    program.arg(binary()?);
    program.args(["convert", "c.md", "--config", "config.yaml"]);
    let (status, shown) = start_as(program, folder.path(), 80)?.interrupt()?.end()?;
    assert!(status.success(), "{:?}", shown.now);
    assert_eq!(timeless(&shown.now), ["Converted c.md to c.pdf in T s"]);
    Ok(())
}
