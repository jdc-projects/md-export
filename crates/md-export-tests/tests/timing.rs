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

use base64::{Engine, prelude::BASE64_STANDARD};
use md_export_tests::described;
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Of each run unless `MD_EXPORT_RANDOM` says otherwise.
const SEEDS: u64 = 4;
/// More than most computers have processors, so that a small one runs as much at the same time.
const AT_ONCE: usize = 8;

/// Notes each time that it is asked, and answers later.
const PLUGIN: &str = r#"
const fs = require("fs");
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
setTimeout(() => console.log(JSON.stringify({ contract: 1, replacements: answer })), process.env.TEST_SEED ? hash % 120 : 0);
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
  picture: { files: ["text/1.md"], output: made, mode: files, format: png }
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

fn folder() -> Result<TempDir> {
    let folder = tempfile::tempdir()?;
    let here = folder.path();
    for name in ["text", "plugin", "asked", "taken-back/text/5.png"] {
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
        // In the way of the last page, so that the others are taken back.
        ("taken-back/text/5.png/in-the-way", ""),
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
    Ok(folder)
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
            } else {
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
fn every_timing_gives_the_same() -> Result {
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

/// Each file is what was there before, or whole.
#[cfg(unix)]
#[test]
fn ctrl_c_leaves_no_half_written_file() -> Result {
    use std::{process::Stdio, thread, time::Duration};

    let expected = expected()?;
    for seed in seeds()? {
        let folder = folder()?;
        let before = files(folder.path())?;
        let run = command(folder.path(), None)?
            .env("MD_EXPORT_AT_ONCE", AT_ONCE.to_string())
            .env("TEST_SEED", seed.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        // Spread over the time that it takes.
        thread::sleep(Duration::from_millis(seed * 7919 % 1500));
        let id = run.id().to_string();
        let _ = Command::new("kill").args(["-INT", &id]).status()?;
        let output = run.wait_with_output()?;
        let left = left(folder.path(), &output)?;
        for (name, data) in &left.files {
            let is_new = name
                .file_name()
                .is_some_and(|name| name.as_encoded_bytes().starts_with(b".tmp"));
            let is_whole = [&before, &expected.files]
                .iter()
                .any(|known| known.get(name) == Some(data));
            // The picture that is only there for a moment.
            let is_taken_back = name.starts_with("taken-back");
            if !is_new && !is_whole && !is_taken_back {
                return Err(format!(
                    "with MD_EXPORT_SEED={seed}: {} is not whole\n{}",
                    name.display(),
                    left.said
                )
                .into());
            }
        }
    }
    Ok(())
}
