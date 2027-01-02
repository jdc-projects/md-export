//! With `--watch`, whatever a document uses leads to a new output when it changes, and nothing else does.

use std::{
    env,
    error::Error,
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Only a failure takes this long.
const PATIENCE: Duration = Duration::from_secs(60);
/// Several times as long as it takes to notice a change.
const QUIET: Duration = Duration::from_millis(1500);

/// md-export while it waits for changes.
struct Watching {
    program: Child,
    messages: Receiver<String>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

impl Watching {
    fn start(folder: &Path, args: &[&str]) -> Result<Self> {
        let binary =
            env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
        let mut program = Command::new(binary)
            .args(args)
            .args(["--watch", "--log-format", "json"])
            .current_dir(folder)
            .env("HOME", folder)
            .env("XDG_CONFIG_HOME", folder.join("settings"))
            .env("APPDATA", folder.join("settings"))
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let lines = BufReader::new(program.stderr.take().ok_or("no messages")?).lines();
        let (sender, messages) = mpsc::channel();
        thread::spawn(move || {
            for line in lines.map_while(std::result::Result::ok) {
                let _ = sender.send(line);
            }
        });
        Ok(Self { program, messages })
    }

    /// Waits for a message that has `text`.
    fn says(&self, text: &str) -> Result {
        let mut said = vec![];
        let start = Instant::now();
        while let Some(rest) = PATIENCE.checked_sub(start.elapsed()) {
            let Ok(message) = self.messages.recv_timeout(rest) else {
                break;
            };
            if message.contains(text) {
                return Ok(());
            }
            said.push(message);
        }
        Err(format!("does not say {text:?}, but: {said:?}").into())
    }

    /// Fails if it does anything for a while.
    fn is_quiet(&self) -> Result {
        match self.messages.recv_timeout(QUIET) {
            Ok(message) => Err(format!("goes on: {message}").into()),
            Err(_) => Ok(()),
        }
    }
}

fn start(files: &[(&str, &str)]) -> Result<TempDir> {
    let folder = tempfile::tempdir()?;
    for (name, text) in files {
        write(folder.path(), name, text)?;
    }
    Ok(folder)
}

fn write(folder: &Path, name: &str, text: &str) -> Result {
    let file = folder.join(name);
    fs::create_dir_all(file.parent().unwrap_or(folder))?;
    Ok(fs::write(file, text)?)
}

/// As many editors save: another file takes its place.
fn replace(folder: &Path, name: &str, text: &str) -> Result {
    write(folder, "new", text)?;
    Ok(fs::rename(folder.join("new"), folder.join(name))?)
}

fn trust(folder: &Path) -> Result {
    let trust = Command::new(env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set")?)
        .args(["trust", "add", "."])
        .current_dir(folder)
        .env("HOME", folder)
        .env("XDG_CONFIG_HOME", folder.join("settings"))
        .env("APPDATA", folder.join("settings"))
        .status()?;
    assert!(trust.success());
    Ok(())
}

/// Waits until an output has `text`, as one change can lead to two conversions.
fn has(folder: &Path, name: &str, text: &str) -> Result {
    let start = Instant::now();
    loop {
        let file = fs::read_to_string(folder.join(name)).unwrap_or_default();
        if file.contains(text) {
            return Ok(());
        }
        if start.elapsed() > PATIENCE {
            return Err(format!("{name} does not get {text:?}").into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn picture(width: u32) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='5'/>")
}

const CONFIG: &str = "{ version: 1, design: ./look, plugins: { includes: { enabled: true } } }";
const PAGE: &str = "First\n\n![a](a.svg)\n\n```include\nfile: part.md\n```\n";

#[test]
fn all_that_a_document_uses_counts() -> Result {
    let folder = start(&[
        ("page.md", PAGE),
        ("a.svg", &picture(11)),
        ("part.md", "A part"),
        ("md-export.yaml", CONFIG),
        ("look/design.yaml", "{ version: 1, primary: '#010203' }"),
    ])?;
    let folder = folder.path();
    let watching = Watching::start(folder, &["convert", "page.md", "-o", "page.html"])?;
    watching.says("Converted page.md")?;
    for text in ["First", "A part", "#010203"] {
        has(folder, "page.html", text)?;
    }
    watching.is_quiet()?;

    write(folder, "page.md", &PAGE.replace("First", "Second"))?;
    has(folder, "page.html", "Second")?;
    replace(folder, "page.md", &PAGE.replace("First", "Third"))?;
    has(folder, "page.html", "Third")?;
    // It may still say that of the change before.
    while watching.messages.recv_timeout(QUIET).is_ok() {}
    let before = fs::read_to_string(folder.join("page.html"))?;
    write(folder, "a.svg", &picture(12345))?;
    watching.says("Converted page.md")?;
    assert_ne!(fs::read_to_string(folder.join("page.html"))?, before);
    write(folder, "part.md", "Another part")?;
    has(folder, "page.html", "Another part")?;
    write(
        folder,
        "look/design.yaml",
        "{ version: 1, primary: '#0a0b0c' }",
    )?;
    has(folder, "page.html", "#0a0b0c")?;
    write(
        folder,
        "md-export.yaml",
        &CONFIG.replace("./look", "{ primary: '#0d0e0f' }"),
    )?;
    has(folder, "page.html", "#0d0e0f")?;
    Ok(())
}

#[test]
fn a_mistake_does_not_end_it() -> Result {
    let folder = start(&[("page.md", "First")])?;
    let folder = folder.path();
    let watching = Watching::start(folder, &["convert", "page.md", "-o", "page.html"])?;
    watching.says("Converted page.md")?;
    // Each is only there once it is put right.
    write(folder, "page.md", "Second ![a](a.svg)")?;
    watching.says("a.svg")?;
    has(folder, "page.html", "First")?;
    write(folder, "a.svg", &picture(11))?;
    has(folder, "page.html", "Second")?;
    write(folder, "md-export.yaml", "{ version: 1, design: ./look }")?;
    watching.says("no such directory")?;
    write(folder, "look/design.yaml", "{ version: 1, colour: red }")?;
    watching.says("unknown")?;
    write(
        folder,
        "look/design.yaml",
        "{ version: 1, primary: '#010203' }",
    )?;
    has(folder, "page.html", "#010203")?;
    fs::remove_file(folder.join("page.md"))?;
    watching.says("page.md")?;
    write(folder, "page.md", "Third")?;
    has(folder, "page.html", "Third")
}

#[test]
fn a_job_gets_new_documents_and_loses_others() -> Result {
    let config = "{ version: 1, jobs: { \
        pages: { files: ['docs/**/*.md'], output: docs/out, mode: files, format: html }, \
        book: { files: ['docs/**/*.md'], output: docs/book.html, mode: combined } } }";
    let folder = start(&[
        ("md-export.yaml", config),
        ("docs/a.md", "First"),
        ("docs/b.md", "# Other"),
    ])?;
    let folder = folder.path();
    let pages = Watching::start(folder, &["run", "pages"])?;
    let book = Watching::start(folder, &["run", "book"])?;
    pages.says("Converted")?;
    book.says("Converted")?;
    // What they write is in the folder that they look at.
    pages.is_quiet()?;
    book.is_quiet()?;
    write(folder, "docs/deep/c.md", "New")?;
    has(folder, "docs/out/docs/deep/c.html", "New")?;
    has(folder, "docs/book.html", "New")?;
    fs::remove_file(folder.join("docs/b.md"))?;
    book.says("Converted")?;
    write(folder, "docs/a.md", "Second")?;
    write(folder, "docs/deep/c.md", "Newer")?;
    has(folder, "docs/out/docs/a.html", "Second")?;
    has(folder, "docs/out/docs/deep/c.html", "Newer")?;
    has(folder, "docs/book.html", "Newer")?;
    assert!(!fs::read_to_string(folder.join("docs/book.html"))?.contains("Other"));
    // Said again at most once for the new document, and not for ever.
    write(folder, "md-export.yaml", "bad: [")?;
    pages.says("bracket")?;
    write(folder, "docs/d.md", "Last")?;
    thread::sleep(Duration::from_secs(1));
    while pages.messages.try_recv().is_ok() {}
    pages.is_quiet()?;
    write(folder, "md-export.yaml", config)?;
    has(folder, "docs/out/docs/d.html", "Last")?;
    Ok(())
}

#[test]
fn a_config_that_changes_starts_nothing_untrusted() -> Result {
    let plugin = "require('fs').writeFileSync(__dirname + '/ran', '')";
    let manifest = "{ contract: 1, name: other, kind: transform, command: [node, plugin.cjs], match: [{ type: code, lang: x }] }";
    let folder = start(&[
        ("page.md", "```x\n```"),
        ("md-export.yaml", "{ version: 1 }"),
        ("other/md-export-plugin.yaml", manifest),
        ("other/plugin.cjs", plugin),
    ])?;
    let folder = folder.path();
    let watching = Watching::start(folder, &["convert", "page.md", "-o", "page.html"])?;
    watching.says("Converted page.md")?;
    let config = "{ version: 1, plugins: { other: { path: ./other } } }";
    write(folder, "md-export.yaml", config)?;
    watching.says("not trusted")?;
    watching.is_quiet()?;
    assert!(!folder.join("other/ran").exists());
    Ok(())
}

const PLUGIN: &str = "{ contract: 1, name: other, kind: transform, command: [python, plugin.py], match: [{ type: code, lang: x }] }";

/// A script for that, which takes a while and says something.
fn plugin(says: &str, seconds: f64) -> String {
    format!(
        "import json, sys, time\n\
        time.sleep({seconds})\n\
        nodes = [{{'type': 'paragraph', 'children': [{{'type': 'text', 'value': '{says}'}}]}}]\n\
        ids = [node['id'] for node in json.load(sys.stdin.buffer)['nodes']]\n\
        print(json.dumps({{'contract': 1, 'replacements': [{{'id': id, 'nodes': nodes}} for id in ids]}}))\n"
    )
}

#[test]
fn what_is_missing_counts_once_it_is_there() -> Result {
    let config = "{ version: 1, plugins: { other: { path: ./other } } }";
    let folder = start(&[("page.md", "```x\n```"), ("md-export.yaml", config)])?;
    let folder = folder.path();
    trust(folder)?;
    let watching = Watching::start(folder, &["convert", "page.md", "-o", "out/page.html"])?;
    watching.says("no such directory")?;
    // The manifest last, as it needs the rest.
    write(folder, "other/plugin.py", &plugin("From it", 0.0))?;
    write(folder, "other/md-export-plugin.yaml", PLUGIN)?;
    watching.says("page.html: ")?;
    fs::create_dir(folder.join("out"))?;
    has(folder, "out/page.html", "From it")?;
    write(folder, "other/plugin.py", &plugin("Changed", 0.0))?;
    has(folder, "out/page.html", "Changed")
}

#[test]
fn a_change_between_two_readers_is_not_missed() -> Result {
    let config = "{ version: 1, plugins: { other: { path: ./other } }, jobs: { \
        pages: { files: ['*.md'], output: out, mode: files, format: html } } }";
    let folder = start(&[
        ("a.md", "![a](a.svg)"),
        ("b.md", "![a](a.svg)\n\n```x\n```"),
        ("a.svg", &picture(11)),
        ("md-export.yaml", config),
        ("other/plugin.py", &plugin("From it", 2.0)),
        ("other/md-export-plugin.yaml", PLUGIN),
    ])?;
    let folder = folder.path();
    trust(folder)?;
    let watching = Watching::start(folder, &["run", "pages"])?;
    thread::sleep(Duration::from_secs(1));
    write(folder, "a.svg", &picture(12345))?;
    watching.says("Converted")?;
    watching.says("Converted")?;
    let page = |name| fs::read_to_string(folder.join(name));
    let own = |page: &str| {
        page.split("base64,")
            .nth(1)
            .map(|data| data[..80].to_owned())
    };
    assert_eq!(own(&page("out/a.html")?), own(&page("out/b.html")?));
    Ok(())
}

#[test]
fn an_output_that_is_in_the_document_too_is_no_change() -> Result {
    let folder = start(&[("page.md", "First")])?;
    let folder = folder.path();
    let args = ["convert", "page.md", "-o", "page.png"];
    let watching = Watching::start(folder, &args)?;
    watching.says("Converted page.md")?;
    write(folder, "page.md", "Second ![a](page.png)")?;
    watching.says("Converted page.md")?;
    watching.is_quiet()
}

/// As `mv` does, which keeps the time of a file.
#[cfg(unix)]
#[test]
fn another_file_of_the_same_time_and_size_counts() -> Result {
    let folder = start(&[("page.md", "First!"), ("other.md", "Second")])?;
    let folder = folder.path();
    let time = fs::metadata(folder.join("page.md"))?.modified()?;
    fs::File::options()
        .write(true)
        .open(folder.join("other.md"))?
        .set_modified(time)?;
    let watching = Watching::start(folder, &["convert", "page.md", "-o", "page.html"])?;
    watching.says("Converted page.md")?;
    fs::rename(folder.join("other.md"), folder.join("page.md"))?;
    has(folder, "page.html", "Second")
}
