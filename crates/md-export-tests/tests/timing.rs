//! Whatever takes longer than the rest, the files, messages and exit code are those of one document at a time.
//!
//! A plugin waits for a time that a seed gives. `MD_EXPORT_RANDOM=<number>` tries that many new ones, and `MD_EXPORT_SEED=<seed>`
//! repeats one that failed.

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::SystemTime,
};
#[cfg(unix)]
use std::{
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_tests::described;
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Of each run unless `MD_EXPORT_RANDOM` says otherwise.
const SEEDS: u64 = 4;
/// More than most computers have processors, so that a small one runs as much at the same time.
const AT_ONCE: usize = 8;

/// Notes each time that it is asked, and answers later. With `TEST_STAYS` it also notes its process, and does not end if md-export did.
const PLUGIN: &str = r#"
const fs = require("fs");
const parent = process.ppid;
if (process.env.TEST_STAYS) fs.writeFileSync(`../running/${process.pid}`, "");
const { nodes } = JSON.parse(fs.readFileSync(0, "utf8"));
const words = nodes.map(({ node }) => node.value).join(" ");
const hash = [...(process.env.TEST_SEED + words)].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) >>> 0, 7);
for (let time = 1; ; time++) {
  try {
    fs.writeFileSync(`../asked/${words}-${time}`, "", { flag: "wx" });
    break;
  } catch {}
}
const answer = nodes.map(({ id, node }) => ({ id, nodes: [{ type: "paragraph", children: [{ type: "text", value: `Waited for ${node.value}` }] }] }));
const isAlone = () => process.ppid === 1 || process.ppid !== parent;
setTimeout(() => {
  console.log(JSON.stringify({ contract: 1, replacements: answer }));
  if (process.env.TEST_STAYS && isAlone()) setTimeout(() => {}, 60000);
}, process.env.TEST_SEED ? hash % 120 : 0);
"#;

const MANIFEST: &str = "
contract: 1
name: wait
kind: transform
command: [node, wait.cjs]
match: [{ type: code, lang: wait }]
";

/// Every kind of job, in several formats, some of which use what another makes, and some of which fail.
const CONFIG: &str = r#"
version: 1
plugins: { wait: { path: ./plugin } }
jobs:
  pages: { files: ["text/*.md"], output: pages, mode: files, format: html }
  words: { files: ["text/*.md"], output: words.zip, format: docx }
  book: { files: ["text/*.md"], output: book.pdf, mode: combined }
  pictures: { files: ["text/*.md"], output: made, mode: files, format: png }
  uses: { files: [uses.md, "text/2.md"], output: uses, mode: files, format: html }
  wrong: { files: ["text/*.md", wrong.md], output: wrong, mode: files, format: html }
  taken-back: { files: ["text/*.md"], output: taken-back, mode: files, format: png }
  after: { files: [after.md, "text/3.md"], output: after.html, mode: combined }
"#;

/// A picture that a job replaces, but not for long.
const EARLIER: (&str, &str) = (
    "taken-back/text/0.png",
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNoAAAAggCBd81ytgAAAABJRU5ErkJggg==",
);

/// The folder of a run.
struct Folder {
    itself: TempDir,
    _obstacle: Obstacle,
}

impl Folder {
    fn path(&self) -> &Path {
        self.itself.path()
    }
}

/// What nothing can be written to, which shows only once the outputs before it are replaced, so that those are taken back.
#[cfg(unix)]
type Obstacle = std::os::unix::net::UnixListener;
#[cfg(windows)]
type Obstacle = fs::File;

#[cfg(unix)]
fn obstacle(path: &Path) -> std::io::Result<Obstacle> {
    Obstacle::bind(path)
}

/// Others may read it, but not replace it.
#[cfg(windows)]
fn obstacle(path: &Path) -> std::io::Result<Obstacle> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    fs::File::options()
        .write(true)
        .create(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
}

fn folder() -> Result<Folder> {
    let itself = tempfile::tempdir()?;
    let here = itself.path();
    for name in ["text", "plugin", "asked", "running", "taken-back/text"] {
        fs::create_dir_all(here.join(name))?;
    }
    for index in 0..6 {
        let mut text = format!("# Page {index}\n\n");
        if index % 2 == 0 {
            text += "<u>A warning\n\n";
        }
        writeln!(text, "```wait\n{index}\n```\n\n```wait\nin-{index}\n```")?;
        fs::write(here.join(format!("text/{index}.md")), text)?;
    }
    for (name, text) in [
        ("uses.md", "![What an earlier job drew](made/text/1.png)\n"),
        ("wrong.md", "```wait\nwrong\n```\n\n![](gone.png)\n"),
        (
            "after.md",
            "![What was there before](taken-back/text/0.png)\n",
        ),
        ("md-export.yaml", CONFIG),
        ("plugin/md-export-plugin.yaml", MANIFEST),
        ("plugin/wait.cjs", PLUGIN),
    ] {
        fs::write(here.join(name), text)?;
    }
    fs::write(here.join(EARLIER.0), BASE64_STANDARD.decode(EARLIER.1)?)?;
    let held = obstacle(&here.join("taken-back/text/5.png"))?;
    Ok(Folder {
        itself,
        _obstacle: held,
    })
}

fn command(folder: &Path, program: Option<&str>) -> Result<Command> {
    let binary =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let mut command = match program {
        Some(script) => {
            let mut command = Command::new("sh");
            command.args(["-c", script, "sh"]).arg(binary);
            command
        }
        None => Command::new(binary),
    };
    command
        .args(["--config", "md-export.yaml"])
        .current_dir(folder)
        .env("SOURCE_DATE_EPOCH", "0");
    Ok(command)
}

type Files = BTreeMap<PathBuf, Vec<u8>>;

/// All that a run leaves behind.
struct Left {
    said: String,
    files: Files,
}

fn left(folder: &Path, output: &Output) -> Result<Left> {
    Ok(Left {
        said: described(output),
        files: files(folder)?,
    })
}

fn files(folder: &Path) -> Result<Files> {
    let mut files = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.is_file() {
                files.insert(path.strip_prefix(folder)?.to_owned(), fs::read(&path)?);
            }
        }
    }
    Ok(files)
}

impl Left {
    fn check(&self, expected: &Self) -> Result {
        if self.said != expected.said {
            return Err(format!("said:\n{}\nnot:\n{}", self.said, expected.said).into());
        }
        let names = self.files.keys().chain(expected.files.keys());
        let differs = |name: &&PathBuf| self.files.get(*name) != expected.files.get(*name);
        let differing: Vec<_> = names.filter(differs).collect();
        if differing.is_empty() {
            Ok(())
        } else {
            Err(format!("other files: {differing:?}").into())
        }
    }
}

/// As it is with one document at a time.
fn expected() -> Result<Left> {
    let folder = folder()?;
    let output = command(folder.path(), None)?
        .env("MD_EXPORT_AT_ONCE", "1")
        .output()?;
    let left = left(folder.path(), &output)?;
    // Else the rest would show nothing.
    assert_eq!(output.status.code(), Some(1), "{}", left.said);
    for (name, is_there) in [
        ("pages/text/5.html", true),
        ("words.zip", true),
        ("book.pdf", true),
        ("uses/uses.html", true),
        ("wrong/text/0.html", false),
        ("made/text/0.png", true),
        ("taken-back/text/1.png", false),
        ("after.html", true),
        ("asked/0 in-0-1", true),
        ("asked/0 in-0-2", false),
    ] {
        let has = left.files.contains_key(Path::new(name));
        assert_eq!(has, is_there, "{name}\n{}", left.said);
    }
    let earlier = left.files.get(Path::new(EARLIER.0));
    assert_eq!(earlier, Some(&BASE64_STANDARD.decode(EARLIER.1)?));
    Ok(left)
}

fn seeds() -> Result<Vec<u64>> {
    if let Ok(seed) = env::var("MD_EXPORT_SEED") {
        return Ok(vec![seed.parse()?]);
    }
    let Ok(count) = env::var("MD_EXPORT_RANDOM") else {
        return Ok((1..=SEEDS).collect());
    };
    let first = SystemTime::UNIX_EPOCH.elapsed()?.as_secs();
    Ok((first..first + count.parse::<u64>()?).collect())
}

#[test]
fn a_random_timing_gives_the_same() -> Result {
    let expected = expected()?;
    for seed in seeds()? {
        let folder = folder()?;
        let output = command(folder.path(), None)?
            .env("MD_EXPORT_AT_ONCE", AT_ONCE.to_string())
            .env("TEST_SEED", seed.to_string())
            .output()?;
        let left = left(folder.path(), &output)?;
        left.check(&expected)
            .map_err(|error| format!("with MD_EXPORT_SEED={seed}: {error}"))?;
    }
    Ok(())
}

/// As some systems allow only 256.
#[cfg(unix)]
#[test]
fn few_open_files_are_enough() -> Result {
    let expected = expected()?;
    let folder = folder()?;
    let output = command(folder.path(), Some(r#"ulimit -n 128 && exec "$@""#))?
        .env("MD_EXPORT_AT_ONCE", "16")
        .env("TEST_SEED", "1")
        .output()?;
    left(folder.path(), &output)?.check(&expected)
}

/// Each file is what was there before, or whole, and nothing goes on.
#[cfg(unix)] // on Windows, md-export ends at Ctrl-C as it does when killed
#[test]
fn ctrl_c_at_a_random_moment_leaves_whole_files() -> Result {
    use std::os::unix::process::ExitStatusExt;

    let expected = expected()?.files;
    let trial = folder()?;
    let start = Instant::now();
    busy(trial.path(), 1)?.wait_with_output()?;
    let usual = start.elapsed();
    let mut had_written = false;
    let seeds = seeds()?;
    for seed in &seeds {
        let folder = folder()?;
        let before = files(folder.path())?;
        let mut run = busy(folder.path(), *seed)?;
        // Half of them once something is written.
        let first = folder.path().join("pages");
        while seed % 2 == 0 && !first.exists() && run.try_wait()?.is_none() {
            thread::sleep(Duration::from_millis(1));
        }
        let share = u32::try_from(seed * 382 % 1000)?;
        thread::sleep(usual * share / if seed % 2 == 0 { 3000 } else { 1000 });
        let id = run.id().to_string();
        let _ = Command::new("kill").args(["-INT", &id]).status()?;
        let output = run.wait_with_output()?;
        let left = files(folder.path())?;
        had_written |= output.status.signal().is_some() && first.exists();
        check_whole(&left, &before, &expected).map_err(|error| {
            format!(
                "with MD_EXPORT_SEED={seed}: {error}\n{}",
                described(&output)
            )
        })?;
        check_all_gone(folder.path())
            .map_err(|error| format!("with MD_EXPORT_SEED={seed}: {error}"))?;
    }
    // Else it showed nothing.
    assert!(
        had_written || seeds.len() == 1,
        "it had always ended before"
    );
    Ok(())
}

#[cfg(unix)]
fn busy(folder: &Path, seed: u64) -> Result<Child> {
    Ok(command(folder, None)?
        .env("MD_EXPORT_AT_ONCE", AT_ONCE.to_string())
        .env("TEST_SEED", seed.to_string())
        .env("TEST_STAYS", "yes")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?)
}

/// They are stopped at once, but not by md-export itself, which has ended.
#[cfg(unix)]
fn check_all_gone(folder: &Path) -> Result {
    let start = Instant::now();
    loop {
        let ids: Vec<_> = fs::read_dir(folder.join("running"))?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_>>()?;
        let shown = Command::new("ps")
            .args(["-o", "pid=,stat=", "-p", &ids.join(",")])
            .output()?;
        let shown = String::from_utf8(shown.stdout)?;
        // A container may have nobody who asks how they ended.
        let running: Vec<_> = shown.lines().filter(|line| !line.contains('Z')).collect();
        if ids.is_empty() || running.is_empty() {
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(10) {
            return Err(format!("still running: {running:?}").into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
fn check_whole(left: &Files, before: &Files, expected: &Files) -> Result {
    if let Some(name) = before.keys().find(|name| !left.contains_key(*name)) {
        return Err(format!("{} is gone", name.display()).into());
    }
    for (name, data) in left.iter().filter(|(name, _)| !name.starts_with("running")) {
        let is_new = name
            .file_name()
            .is_some_and(|name| name.as_encoded_bytes().starts_with(b".tmp"));
        // One that would be taken back is the same as in the job that draws it too.
        let drawn = name
            .strip_prefix("taken-back")
            .map(|name| Path::new("made").join(name));
        let known = [
            before.get(name),
            expected.get(name),
            drawn.ok().and_then(|name| expected.get(&name)),
        ];
        if !is_new && !known.contains(&Some(data)) {
            return Err(format!("{} is not whole", name.display()).into());
        }
    }
    Ok(())
}
