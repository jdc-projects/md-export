//! Converts random documents, and checks what must be true of any.
//!
//! Each file in `random/` is a run with its own seed. `MD_EXPORT_RANDOM=<number>` makes it a longer one with other seeds:
//! that many times as many documents, from a seed that it prints. `MD_EXPORT_SEED=<seed>` repeats one.

mod damage;
mod documents;

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use proptest::{
    collection::vec,
    prelude::*,
    test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner},
};
use serde::Deserialize;

use crate::{Result, agree, command, docx, html, look};

/// Each needs a run of the program for each format, so one has many documents.
const TOGETHER: usize = 12;
/// Nothing here takes a tenth of it.
const LONGEST: Duration = Duration::from_secs(120);
/// For making a failing document short.
const SHORTENING: Duration = Duration::from_secs(60);
/// How many damaged documents could not be converted, of all.
static REFUSED: AtomicUsize = AtomicUsize::new(0);
static TRIED: AtomicUsize = AtomicUsize::new(0);
static PICTURES: LazyLock<BTreeMap<PathBuf, Vec<u8>>> = LazyLock::new(|| {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
    damage::pictures(&cases).unwrap_or_default() // without them, too many documents are refused
});
const FORMATS: [&str; 4] = ["html", "pdf", "docx", "png"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    documents: Kind,
    /// Of up to `TOGETHER` documents each.
    rounds: u32,
    /// A mistake put in on purpose: a page must not have this, which has to be found in a document of so many characters.
    planted: Option<(String, usize)>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// Built from all that Markdown can hold.
    Sensible,
    /// Pages of the corpus with parts cut, copied and put in.
    Damaged,
}

pub(crate) fn run(path: &Path) -> datatest_stable::Result<()> {
    let run: Run = toml::from_str(&fs::read_to_string(path)?)?;
    let (mut runner, seed) = runner(path, &run)?;
    let check = |documents: &[String]| match &run.planted {
        Some((text, _)) => planted(documents, text),
        None => check(documents, run.documents),
    };
    let fails = |documents: Vec<String>| {
        check(&documents).map_err(|error| TestCaseError::fail(error.to_string()))
    };
    let found = match run.documents {
        Kind::Sensible => {
            let documents = documents::document().prop_map(|blocks| documents::written(&blocks));
            runner.run(&vec(documents, 1..=TOGETHER), fails)
        }
        Kind::Damaged => {
            let cases = path
                .parent()
                .and_then(Path::parent)
                .ok_or("no cases")?
                .join("cases");
            let documents = damage::document(damage::pages(&cases)?);
            runner.run(&vec(documents, 1..=TOGETHER), fails)
        }
    };
    let (documents, what) = match found {
        Ok(()) if run.planted.is_some() => return Err("the mistake was not found".into()),
        // Else it would check hardly anything.
        Ok(()) if REFUSED.load(Relaxed) * 2 > TRIED.load(Relaxed) => {
            return Err("most documents were refused".into());
        }
        Ok(()) => return Ok(()),
        Err(TestError::Abort(reason)) => return Err(reason.to_string().into()),
        Err(TestError::Fail(reason, documents)) => (documents, reason.to_string()),
    };
    let (document, what) = shortened(&documents, what, &check);
    match run.planted {
        Some((_, most)) if document.len() <= most => Ok(()),
        _ => Err(format!("with {seed}: {what}\n\n{document}\n(as a string: {document:?})").into()),
    }
}

/// And what repeats it.
fn runner(path: &Path, run: &Run) -> Result<(TestRunner, String)> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let times = env::var("MD_EXPORT_RANDOM")
        .ok()
        .map(|times| times.parse::<u32>())
        .transpose()?;
    let seed = match (env::var("MD_EXPORT_SEED"), times) {
        (Ok(seed), _) => seed.parse()?,
        (Err(_), Some(_)) => std::time::SystemTime::UNIX_EPOCH.elapsed()?.as_secs(),
        (Err(_), None) => 1,
    };
    let mut bytes = [0; 32];
    let start = format!("{seed} {name}");
    for (to, from) in bytes.iter_mut().zip(start.bytes()) {
        *to = from;
    }
    let times = if run.planted.is_some() {
        1
    } else {
        times.unwrap_or(1)
    };
    let config = Config {
        cases: run.rounds * times,
        failure_persistence: None,
        max_shrink_iters: 0, // `shortened` does it for one document, which is much quicker
        ..Config::default()
    };
    let runner = TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &bytes));
    let seed = format!("MD_EXPORT_RANDOM={times} MD_EXPORT_SEED={seed}");
    Ok((runner, seed))
}

/// The shortest document that still fails, and how: without the lines, then the words, then the characters that do not matter.
fn shortened(
    documents: &[String],
    mut what: String,
    check: &dyn Fn(&[String]) -> Result<()>,
) -> (String, String) {
    let start = Instant::now();
    let kind = kind_of(&what);
    let mut fails = |document: &str| {
        if start.elapsed() > SHORTENING {
            return false;
        }
        let error = check(&[document.into()])
            .err()
            .map(|error| error.to_string());
        // Another mistake than the first would be a surprise.
        let error = error.filter(|error| kind_of(error) == kind);
        let is_same = error.is_some();
        what = error.unwrap_or_else(|| std::mem::take(&mut what));
        is_same
    };
    let Some(mut document) = documents.iter().find(|document| fails(document)).cloned() else {
        return (documents.join("\n=== only together with ===\n"), what);
    };
    for ends in [['\n', '\n'], ['\n', ' ']] {
        let parts: Vec<_> = document.split_inclusive(ends).map(Into::into).collect();
        document = without_parts(parts, &mut fails);
    }
    if document.len() < 200 {
        document = without_parts(document.chars().map(Into::into).collect(), &mut fails);
    }
    (document, what)
}

/// Such as `PDF: items`, without the document and the details.
fn kind_of(what: &str) -> String {
    let what = what.split_once(".md: ").map_or(what, |(_, what)| what);
    what.split(['"', '[', '<'])
        .next()
        .unwrap_or_default()
        .into()
}

/// Leaves out as many as it can at once, then fewer.
fn without_parts(mut parts: Vec<String>, fails: &mut dyn FnMut(&str) -> bool) -> String {
    let mut count = parts.len().div_ceil(2);
    loop {
        let mut at = 0;
        while at < parts.len() {
            let mut fewer = parts.clone();
            fewer.drain(at..(at + count).min(parts.len()));
            if fails(&fewer.concat()) {
                parts = fewer;
            } else {
                at += count;
            }
        }
        if count <= 1 {
            return parts.concat();
        }
        count = count.div_ceil(2);
    }
}

fn planted(documents: &[String], text: &str) -> Result<()> {
    let folder = Folder::new(documents)?;
    folder.run("html", "out")?;
    for index in 0..documents.len() {
        if String::from_utf8(folder.read("html", "out", index)?)?.contains(text) {
            return Err("found".into());
        }
    }
    Ok(())
}

fn check(documents: &[String], kind: Kind) -> Result<()> {
    let mut documents = documents.to_vec();
    let mut folder = Folder::new(&documents)?;
    if kind == Kind::Damaged {
        // One can rightly be refused, if that says why. The rest must then work.
        let refused = folder.refused()?;
        let _ = REFUSED.fetch_add(refused.len(), Relaxed);
        let _ = TRIED.fetch_add(documents.len(), Relaxed);
        if !refused.is_empty() {
            let mut index = 0;
            documents.retain(|_| {
                index += 1;
                !refused.contains(&(index - 1))
            });
            folder = Folder::new(&documents)?;
        }
    }
    if documents.is_empty() {
        return Ok(());
    }
    let mut warnings = vec![];
    for format in FORMATS {
        warnings.push(folder.run(format, "out")?);
    }
    for format in ["html", "pdf", "docx"] {
        folder.run(format, "again")?;
    }
    for (index, document) in documents.iter().enumerate() {
        let name = format!(" {index}.md: ");
        let own = |all: &String| -> String {
            all.split_inclusive('\n')
                .filter(|line| line.contains(&name))
                .collect()
        };
        let warnings: Vec<_> = warnings.iter().map(own).collect();
        check_one(&folder, index, document, &warnings, kind)
            .map_err(|error| format!("{index}.md: {error}"))?;
    }
    Ok(())
}

fn check_one(
    folder: &Folder,
    index: usize,
    document: &str,
    warnings: &[String],
    kind: Kind,
) -> Result<()> {
    for format in ["html", "pdf", "docx"] {
        if folder.read(format, "out", index)? != folder.read(format, "again", index)? {
            return Err(format!("a second run gave a different {format}").into());
        }
    }
    let page = String::from_utf8(folder.read("html", "out", index)?)?;
    let pdf = folder.read("pdf", "out", index)?;
    let word = folder.read("docx", "out", index)?;
    html::check(&page)?;
    docx::check(&word, &[])?;
    keep(document, &word)?;
    if !document.trim().is_empty() {
        look::check_opens(&folder.read("png", "out", index)?)?;
    }
    let mut found = agree::differences(&agree::Files {
        html: (&page, &warnings[0]),
        pdf: (&pdf, &warnings[1]),
        word: (&word, &warnings[2]),
        png: Some(&warnings[3]),
    })?;
    if kind == Kind::Sensible {
        let lost = agree::lost(document, &page, &warnings[0])?;
        if !lost.is_empty() {
            found.push(format!("lost without a warning: {lost:?}"));
        }
    }
    if found.is_empty() {
        Ok(())
    } else {
        Err(found.join("\n").into())
    }
}

/// With its document beside it, as the name says nothing.
fn keep(document: &str, word: &[u8]) -> Result<()> {
    let Some(folder) = env::var_os("MD_EXPORT_KEEP_WORD") else {
        return Ok(());
    };
    let name = format!("random-{}", &md_export_tests::checksum(document)[..16]);
    fs::write(Path::new(&folder).join(format!("{name}.txt")), document)?;
    docx::keep(&name, word)
}

struct Folder {
    here: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Folder {
    fn new(documents: &[String]) -> Result<Self> {
        let folder = Self {
            here: tempfile::tempdir()?,
            home: tempfile::tempdir()?,
        };
        let mut config = String::from(
            "{ version: 1, plugins: { callouts: { enabled: true }, contents: { enabled: true }, numbering: { enabled: true }, maths: { enabled: true } }, jobs: {",
        );
        for format in FORMATS {
            for to in ["out", "again"] {
                write!(
                    config,
                    "{format}-{to}: {{ files: ['*.md'], format: {format}, mode: files, output: {format}-{to} }},"
                )?;
            }
        }
        config += "} }";
        fs::write(folder.here.path().join("md-export.yaml"), config)?;
        for (name, data) in PICTURES.iter() {
            let path = folder.here.path().join(name);
            fs::create_dir_all(path.parent().unwrap_or(&path))?;
            fs::write(path, data)?;
        }
        let icon = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'><path d='M0 0h20v20H0z'/></svg>";
        fs::write(folder.here.path().join("icon.svg"), icon)?;
        for (index, document) in documents.iter().enumerate() {
            fs::write(folder.here.path().join(format!("{index}.md")), document)?;
        }
        Ok(folder)
    }

    fn read(&self, format: &str, to: &str, index: usize) -> Result<Vec<u8>> {
        let path = self
            .here
            .path()
            .join(format!("{format}-{to}/{index}.{format}"));
        fs::read(path).map_err(|error| format!("{index}.{format}: {error}").into())
    }

    /// Converts all, and gives the warnings.
    fn run(&self, format: &str, to: &str) -> Result<String> {
        let (code, said) = self.start(format, to)?;
        if code == Some(0) {
            Ok(said)
        } else {
            Err(format!("{format}: ended with {code:?}: {said}").into())
        }
    }

    /// The documents that cannot be converted, by number.
    fn refused(&self) -> Result<BTreeSet<usize>> {
        let mut refused = BTreeSet::new();
        for format in FORMATS {
            let (code, said) = self.start(format, "out")?;
            let names = said.lines().filter_map(|line| {
                line.trim_start()
                    .strip_prefix("ERROR ")?
                    .split_once(".md: ")
            });
            let count = refused.len();
            for (name, _) in names {
                refused.insert(name.parse()?);
            }
            let is_told = match code {
                Some(0) => true,
                Some(1) => refused.len() > count || !refused.is_empty(),
                _ => false,
            };
            if !is_told {
                return Err(
                    format!("{format}: ended with {code:?} without a reason: {said}").into(),
                );
            }
        }
        Ok(refused)
    }

    fn start(&self, format: &str, to: &str) -> Result<(Option<i32>, String)> {
        let binary =
            env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
        let said = self.here.path().join("said.txt");
        let mut child = command(&binary, self.home.path(), self.here.path())
            .args(["run", &format!("{format}-{to}")])
            .env("SOURCE_DATE_EPOCH", "1769850000")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(fs::File::create(&said)?)
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                return Ok((
                    status.code(),
                    String::from_utf8_lossy(&fs::read(said)?).into_owned(),
                ));
            }
            if start.elapsed() > LONGEST {
                child.kill()?;
                child.wait()?;
                return Err(format!("{format}: did not end").into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
