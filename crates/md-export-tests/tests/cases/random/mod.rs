//! Converts random documents, also with random settings, and checks what must be true of any.
//!
//! Each file in `random/` is a run with its own seed. `MD_EXPORT_RANDOM=<number>` makes it a longer one with other seeds:
//! that many times as many documents, from a seed that it prints. `MD_EXPORT_SEED=<seed>` repeats one.

mod damage;
mod documents;
mod settings;

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::LazyLock,
    time::{Duration, Instant},
};

use proptest::{
    collection::vec,
    prelude::*,
    sample::{select, subsequence},
    test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Result, agree, command, docx, html, look};
use settings::Change;

/// Each needs a run of the program for each format, so one has many documents.
const TOGETHER: usize = 12;
/// Nothing here takes a tenth of it.
const LONGEST: Duration = Duration::from_secs(120);
/// For making a failing document short.
const SHORTENING: Duration = Duration::from_secs(60);
static PICTURES: LazyLock<BTreeMap<PathBuf, Vec<u8>>> = LazyLock::new(|| {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
    damage::pictures(&cases).unwrap_or_default() // without them, too many documents are refused
});
/// For what a design says of a cover, a subtitle and the names in a header.
const FRONT_MATTER: [&str; 3] = [
    "",
    "---\ntitle: The harbour\nsubtitle: For all who work there\nauthor: [Ann Example, Bo & Co]\ndate: 2026-01-02\n---\n\n",
    "---\nsubtitle: Nothing but a subtitle\nlang: de\n---\n\n",
];
const ICON: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'><path d='M0 0h20v20H0z'/></svg>";
const FORMATS: [&str; 4] = ["html", "pdf", "docx", "png"];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    documents: Kind,
    /// Of up to `TOGETHER` documents each.
    rounds: u32,
    /// A mistake put in on purpose: a page must not have this, which has to be found in a document of so many characters.
    planted: Option<(String, usize)>,
    /// The defaults without it.
    settings: Option<Settings>,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Settings {
    Right,
    /// One is, which must be said, whatever the documents.
    Wrong,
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
    let count = Count::default();
    let check = |documents: &[String], changes: &[Change]| match &run.planted {
        Some((text, _)) => planted(documents, changes, text),
        None if run.settings == Some(Settings::Wrong) => check_refused(changes),
        None => check(documents, changes, run.documents, &count),
    };
    let fails = |(documents, changes): (Vec<String>, Vec<Change>)| {
        check(&documents, &changes).map_err(|error| TestCaseError::fail(error.to_string()))
    };
    let found = runner.run(&(documents(&run)?, changes(&run)?), fails);
    let (documents, changes, what) = match found {
        Ok(()) if run.planted.is_some() => return Err("the mistake was not found".into()),
        // Else it would check hardly anything.
        Ok(()) if count.refused.get() * 2 > count.tried.get() => {
            return Err("most documents were refused".into());
        }
        Ok(()) => return Ok(()),
        Err(TestError::Abort(reason)) => return Err(reason.to_string().into()),
        Err(TestError::Fail(reason, (documents, changes))) => {
            (documents, changes, reason.to_string())
        }
    };
    let short = shortened(&documents, changes, what, &check);
    let Short {
        document,
        changes,
        what,
    } = short;
    match run.planted {
        Some((_, most)) if document.len() <= most && changes.len() <= 1 => Ok(()),
        _ => {
            let settings: Vec<_> = changes.iter().map(ToString::to_string).collect();
            let settings = settings.join("\n");
            Err(format!(
                "with {seed}: {what}\n\n{settings}\n\n{document}\n(as a string: {document:?})"
            )
            .into())
        }
    }
}

fn documents(run: &Run) -> Result<BoxedStrategy<Vec<String>>> {
    if run.settings == Some(Settings::Wrong) {
        return Ok(Just(vec!["# A\n".into()]).boxed());
    }
    let one = match run.documents {
        Kind::Sensible => documents::document()
            .prop_map(|blocks| documents::written(&blocks))
            .boxed(),
        Kind::Damaged => {
            let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
            damage::document(damage::pages(&cases)?).boxed()
        }
    };
    if run.settings.is_none() || run.planted.is_some() {
        return Ok(vec(one, 1..=TOGETHER).boxed());
    }
    // What random documents do not have, such as a diagram.
    let samples: Vec<_> = settings::samples(root())?
        .into_iter()
        .map(|sample| sample.text)
        .collect();
    let samples = subsequence(samples, 1..=4);
    let one = (select(FRONT_MATTER.to_vec()), one).prop_map(|(front, own)| format!("{front}{own}"));
    Ok((vec(one, 1..=TOGETHER / 2), samples)
        .prop_map(|(own, samples)| [own, samples].concat())
        .boxed())
}

fn changes(run: &Run) -> Result<BoxedStrategy<Vec<Change>>> {
    Ok(match run.settings {
        None => Just(vec![]).boxed(),
        Some(Settings::Right) => settings::right(settings::all(root())?).boxed(),
        Some(Settings::Wrong) => settings::wrong(settings::all(root())?).boxed(),
    })
}

/// Of the repository.
fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// And what repeats it.
fn runner(path: &Path, run: &Run) -> Result<(TestRunner, String)> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let times = env::var("MD_EXPORT_RANDOM")
        .ok()
        .map(|times| times.parse::<u32>())
        .transpose()?;
    let seed = match (env::var("MD_EXPORT_SEED"), times) {
        // Another might not have what it takes to find the mistake.
        _ if run.planted.is_some() => 1,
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

type Check<'a> = &'a dyn Fn(&[String], &[Change]) -> Result<()>;

struct Short {
    document: String,
    changes: Vec<Change>,
    what: String,
}

/// The shortest document that still fails, and how: without the settings, the lines, then the words, then the characters
/// that do not matter.
fn shortened(
    documents: &[String],
    mut changes: Vec<Change>,
    mut what: String,
    check: Check,
) -> Short {
    let start = Instant::now();
    let kind = kind_of(&what);
    let mut fails = |document: &str, changes: &[Change]| {
        if start.elapsed() > SHORTENING {
            return false;
        }
        let error = check(&[document.into()], changes)
            .err()
            .map(|error| error.to_string());
        // Another mistake than the first would be a surprise.
        let error = error.filter(|error| kind_of(error) == kind);
        let is_same = error.is_some();
        what = error.unwrap_or_else(|| std::mem::take(&mut what));
        is_same
    };
    let alone = documents
        .iter()
        .find(|document| fails(document, &changes))
        .cloned();
    let Some(mut document) = alone else {
        return Short {
            document: documents.join("\n=== only together with ===\n"),
            changes,
            what,
        };
    };
    changes = without_parts(changes, &mut |changes| fails(&document, changes));
    let mut shorter = |parts: Vec<String>| {
        without_parts(parts, &mut |parts| fails(&parts.concat(), &changes)).concat()
    };
    for ends in [['\n', '\n'], ['\n', ' ']] {
        document = shorter(document.split_inclusive(ends).map(Into::into).collect());
    }
    if document.len() < 200 {
        document = shorter(document.chars().map(Into::into).collect());
    }
    Short {
        document,
        changes,
        what,
    }
}

/// Such as `PDF: items`, without the document and the details.
fn kind_of(what: &str) -> String {
    // With what went wrong in one document, and not that others are not written either.
    let what = what.split_once(".md: ").map_or(what, |(_, what)| what);
    let what = what.lines().next().unwrap_or_default();
    what.split(['"', '[', '<'])
        .next()
        .unwrap_or_default()
        .into()
}

/// Leaves out as many as it can at once, then fewer.
fn without_parts<T: Clone>(mut parts: Vec<T>, fails: &mut dyn FnMut(&[T]) -> bool) -> Vec<T> {
    let mut count = parts.len().div_ceil(2);
    loop {
        let mut at = 0;
        while at < parts.len() {
            let mut fewer = parts.clone();
            fewer.drain(at..(at + count).min(parts.len()));
            if fails(&fewer) {
                parts = fewer;
            } else {
                at += count;
            }
        }
        if count <= 1 {
            return parts;
        }
        count = count.div_ceil(2);
    }
}

fn planted(documents: &[String], changes: &[Change], text: &str) -> Result<()> {
    let folder = Folder::new(documents, changes)?;
    folder.run("html", "out")?;
    for index in 0..documents.len() {
        if String::from_utf8(folder.read("html", "out", index)?)?.contains(text) {
            return Err("found".into());
        }
    }
    Ok(())
}

/// One clear message, and nothing made.
fn check_refused(changes: &[Change]) -> Result<()> {
    if changes.is_empty() {
        return Ok(());
    }
    let folder = Folder::new(&["# A\n".into()], changes)?;
    let name = match changes[0].path.last() {
        Some(name) if name == "file" => "logo", // which is what it is of
        name => name.map_or("", String::as_str),
    };
    // A page in HTML has no paper that could be wrong.
    let format = match &*changes[0].path[1] {
        "html" | "png" | "docx" => &*changes[0].path[1],
        _ => "pdf",
    };
    let job = format!("{format}-out");
    let mut tries = vec![vec!["config", "check"]];
    // Other plugins are not asked if there is nothing for them.
    if changes[0].path[0] == "design" || FORMATS.contains(&&*changes[0].path[1]) {
        tries.push(vec!["run", &job]);
    }
    for args in tries {
        let (code, said) = folder.start(&args)?;
        let is_one = said.matches("ERROR ").count() == 1 && said.trim_end().lines().count() == 1;
        if !matches!(code, Some(2 | 3)) || !is_one || !said.contains(name) {
            return Err(format!("`{}` ended with {code:?}: {said:?}", args.join(" ")).into());
        }
        if folder.here.path().join(&job).exists() {
            return Err("there is output".into());
        }
    }
    Ok(())
}

/// Margins can be right for one paper and not for another.
fn has_room(folder: &Folder) -> Result<bool> {
    let (code, said) = folder.start(&["config", "check"])?;
    match code {
        Some(0) => Ok(true),
        Some(2) if said.contains(".margin: ") => Ok(false),
        _ => Err(format!("the settings are refused, with {code:?}: {said}").into()),
    }
}

/// How many documents could not be converted, of all.
#[derive(Default)]
struct Count {
    refused: Cell<usize>,
    tried: Cell<usize>,
}

impl Count {
    fn add(&self, refused: usize, tried: usize) {
        self.refused.update(|count| count + refused);
        self.tried.update(|count| count + tried);
    }
}

fn check(documents: &[String], changes: &[Change], kind: Kind, count: &Count) -> Result<()> {
    let mut documents = documents.to_vec();
    let mut folder = Folder::new(&documents, changes)?;
    if !changes.is_empty() && !has_room(&folder)? {
        count.add(documents.len(), documents.len());
        return Ok(());
    }
    if kind == Kind::Damaged || !changes.is_empty() {
        // One can rightly be refused, if that says why. The rest must then work.
        let refused = match kind {
            Kind::Damaged => folder.refused(&FORMATS, "")?,
            Kind::Sensible => folder.refused(&["png"], "the image would be too large")?,
        };
        count.add(refused.len(), documents.len());
        if !refused.is_empty() {
            let mut index = 0;
            documents.retain(|_| {
                index += 1;
                !refused.contains(&(index - 1))
            });
            folder = Folder::new(&documents, changes)?;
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
    let has_contents = settings::has_contents(changes);
    for (index, document) in documents.iter().enumerate() {
        let name = format!(" {index}.md: ");
        let own = |all: &String| -> String {
            all.split_inclusive('\n')
                .filter(|line| line.contains(&name))
                .collect()
        };
        let warnings: Vec<_> = warnings.iter().map(own).collect();
        check_one(&folder, index, document, &warnings, kind, has_contents)
            .map_err(|error| format!("{index}.md: {error}"))?;
        let settings = fs::read_to_string(folder.here.path().join("md-export.yaml"))?;
        let design = fs::read_to_string(folder.here.path().join("design/design.yaml"));
        let design = design.unwrap_or_default();
        keep(
            &format!("{settings}\n{design}\n\n{document}"),
            &folder.read("docx", "out", index)?,
        )?;
    }
    Ok(())
}

fn check_one(
    folder: &Folder,
    index: usize,
    document: &str,
    warnings: &[String],
    kind: Kind,
    has_contents: bool,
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
    if !document.trim().is_empty() {
        look::check_opens(&folder.read("png", "out", index)?)?;
    }
    let page = if has_contents {
        without_contents(&page)
    } else {
        page
    };
    // Without tags, nothing says what is what.
    let mut found = if warnings[1].contains("the PDF has no tags") {
        vec![]
    } else {
        agree::differences(&agree::Files {
            html: (&page, &warnings[0]),
            pdf: (&pdf, &warnings[1]),
            word: (&word, &warnings[2]),
            png: Some(&warnings[3]),
        })?
    };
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

/// Without the list at its start that only HTML was asked for.
fn without_contents(page: &str) -> String {
    let list = page.split_once("<nav aria-label=");
    let rest = list.and_then(|(before, list)| Some((before, list.split_once("</nav>")?.1)));
    rest.map_or_else(|| page.into(), |(before, after)| format!("{before}{after}"))
}

/// With its document and settings beside it, as the name says nothing.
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
    fn new(documents: &[String], changes: &[Change]) -> Result<Self> {
        let folder = Self {
            here: tempfile::tempdir()?,
            home: tempfile::tempdir()?,
        };
        folder.set_up(changes)?;
        for (name, data) in PICTURES.iter() {
            let path = folder.here.path().join(name);
            fs::create_dir_all(path.parent().unwrap_or(&path))?;
            fs::write(path, data)?;
        }
        fs::write(folder.here.path().join("icon.svg"), ICON)?;
        for (index, document) in documents.iter().enumerate() {
            fs::write(folder.here.path().join(format!("{index}.md")), document)?;
        }
        Ok(folder)
    }

    fn set_up(&self, changes: &[Change]) -> Result<()> {
        let here = self.here.path();
        let mut all = json!({ "version": 1, "plugins": {}, "jobs": {} });
        for sample in settings::samples(root())? {
            all["plugins"][&sample.plugin]["enabled"] = true.into();
            sample.copy_files(here)?;
        }
        for name in ["callouts", "contents"] {
            all["plugins"][name]["enabled"] = true.into();
        }
        for format in FORMATS {
            for to in ["out", "again"] {
                let name = format!("{format}-{to}");
                all["jobs"][&name] =
                    json!({ "files": ["*.md"], "format": format, "mode": "files", "output": name });
            }
        }
        settings::put(changes, &mut all);
        if let Some(Value::Object(mut design)) =
            all.as_object_mut().and_then(|it| it.remove("design"))
        {
            all["design"] = "./design".into();
            design.insert("version".into(), 1.into());
            fs::create_dir(here.join("design"))?;
            fs::write(
                here.join("design/design.yaml"),
                Value::from(design).to_string(),
            )?;
            fs::write(here.join("design").join(settings::ICON), ICON)?;
        }
        Ok(fs::write(here.join("md-export.yaml"), all.to_string())?)
    }

    fn read(&self, format: &str, to: &str, index: usize) -> Result<Vec<u8>> {
        let path = self
            .here
            .path()
            .join(format!("{format}-{to}/{index}.{format}"));
        // An image of each page has its number in the name.
        let first = path.with_file_name(format!("{index}-1.{format}"));
        let path = if first.exists() { first } else { path };
        fs::read(path).map_err(|error| format!("{index}.{format}: {error}").into())
    }

    /// Converts all, and gives the warnings.
    fn run(&self, format: &str, to: &str) -> Result<String> {
        let (code, said) = self.start(&["run", &format!("{format}-{to}")])?;
        if code == Some(0) {
            Ok(said)
        } else {
            let errors: Vec<_> = said
                .lines()
                .filter(|line| line.contains("ERROR "))
                .collect();
            Err(format!("{format}: ended with {code:?}: {}", errors.join("\n")).into())
        }
    }

    /// The documents that cannot be converted, by number. Each has `why` in what is said of it.
    fn refused(&self, formats: &[&str], why: &str) -> Result<BTreeSet<usize>> {
        let mut refused = BTreeSet::new();
        for format in formats {
            let (code, said) = self.start(&["run", &format!("{format}-out")])?;
            let names = said.lines().filter_map(|line| {
                line.trim_start()
                    .strip_prefix("ERROR ")?
                    .split_once(".md: ")
            });
            let names: Vec<_> = names.collect();
            if let Some((_, what)) = names.iter().find(|(_, what)| !what.contains(why)) {
                return Err(format!("{format}: refused: {what}").into());
            }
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

    fn start(&self, args: &[&str]) -> Result<(Option<i32>, String)> {
        let binary =
            env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
        let said = self.here.path().join("said.txt");
        let mut child = command(&binary, self.home.path(), self.here.path())
            .args(args)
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
                return Err(format!("{}: did not end", args.join(" ")).into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
