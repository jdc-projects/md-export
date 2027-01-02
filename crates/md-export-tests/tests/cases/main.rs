mod agree;
mod approved;
mod docx;
mod html;
mod look;
mod made;
mod pdf;
mod random;

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    ffi::OsStr,
    fs,
    io::Write,
    path::{MAIN_SEPARATOR, Path, PathBuf},
    process::{Command, Output, Stdio},
};

use serde::Deserialize;
use tempfile::TempDir;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    args: Vec<String>,
    #[serde(default)]
    stdin: String,
    #[serde(default)]
    env: BTreeMap<String, String>,
    /// Symbolic links to make first, by name, as Git on Windows may not.
    #[serde(default)]
    links: BTreeMap<String, String>,
    /// Files to write first, by path, for a case with many small ones.
    #[serde(default)]
    files: BTreeMap<String, String>,
    /// Files that several cases of the suite have, from its directory.
    #[serde(default)]
    shared: Vec<String>,
    /// Directories whose configs may add plugins, trusted before the run.
    #[serde(default)]
    trust: Vec<String>,
    /// Whether the case only makes sense on Linux and macOS.
    #[serde(default)]
    unix_only: bool,
    /// The parts of the Word file that `approved-word.xml` has, such as `styles`.
    #[serde(default)]
    approved_word: Vec<String>,
    /// Whether `approved-page.html` has what the HTML page says.
    #[serde(default)]
    approved_page: bool,
    expect: Expect,
    pdf: Option<pdf::Expect>,
    html: Option<html::Expect>,
    docx: Option<docx::Expect>,
    png: Option<look::Expect>,
}

impl Case {
    /// One that only converts this.
    fn of(markdown: &str) -> Self {
        Self {
            args: ["convert", "page.md"].map(Into::into).into(),
            files: [("page.md".into(), markdown.into())].into(),
            ..Self::default()
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    code: i32,
    stdout: Vec<String>,
    stderr: Vec<String>,
    /// How many lines stderr has, where any others would be a mistake.
    stderr_lines: Option<usize>,
    /// Files that must not be there afterwards.
    #[serde(default)]
    absent: Vec<String>,
    /// All that directories and zip archives must hold afterwards, in order, with some of the text of each.
    #[serde(default)]
    made: BTreeMap<String, Vec<(String, String)>>,
}

fn run(path: &Path) -> datatest_stable::Result<()> {
    let case: Case = toml::from_str(&fs::read_to_string(path)?)?;
    let source = path.parent().ok_or("a case needs a directory")?;

    let is_word_made = case.docx.is_some() || is_for_all_formats(source);
    if !case.approved_word.is_empty() && !is_word_made {
        return Err("it has approved_word, but makes no Word file".into());
    }
    if case.approved_page && !is_for_all_formats(source) {
        return Err("it has approved_page, but makes no page to compare".into());
    }
    if case.unix_only && !cfg!(unix) {
        return Ok(());
    }

    let home = tempfile::tempdir()?;
    let user = user_folder(home.path(), source)?;
    if is_only_word() && case.docx.is_none() && is_for_all_formats(source) {
        return check_formats(&case, source, home.path());
    }
    let (folder, output) = start(&case, source, home.path())?;
    let here = folder.path().canonicalize()?;
    let shown = |text| shown(text, &user, &here);
    let stderr = shown(&output.stderr);
    if output.status.code() != Some(case.expect.code) {
        return Err(format!("{}, not {}\n{stderr}", output.status, case.expect.code).into());
    }
    if let Some(file) = case
        .expect
        .absent
        .iter()
        .find(|file| here.join(file).exists())
    {
        return Err(format!("made {file}\n{stderr}").into());
    }
    check("stderr", &stderr, &case.expect.stderr)?;
    let lines = stderr.lines().count();
    if case
        .expect
        .stderr_lines
        .is_some_and(|expected| expected != lines)
    {
        return Err(format!("stderr has {lines} lines:\n{stderr}").into());
    }
    let made = made::check(&here, &case.expect.made)?;
    if case.pdf.as_ref().is_none_or(|pdf| pdf.file != "-") {
        let stdout = shown(&output.stdout);
        check("stdout", &stdout, &case.expect.stdout)?;
    }
    if !made.is_empty() {
        let (again, _) = start(&case, source, home.path())?;
        if made != made::check(again.path(), &case.expect.made)? {
            return Err("a second run made something else".into());
        }
    }
    docx::keep_all(&name_of(source), &here)?;
    check_documents(&case, source, home.path(), (folder.path(), &output))
}

fn check_documents(
    case: &Case,
    source: &Path,
    home: &Path,
    (folder, output): (&Path, &Output),
) -> datatest_stable::Result<()> {
    if let Some(expected) = &case.html {
        let (again, _) = start(case, source, home)?;
        if expected.check(folder)? != expected.check(again.path())? {
            return Err("a second run gave a different page".into());
        }
    }
    if let Some(expected) = &case.docx {
        let (again, _) = start(case, source, home)?;
        let word = expected.check(folder)?;
        docx::approve(&word, &case.approved_word, source)?;
        if word != expected.check(again.path())? {
            return Err("a second run gave a different file".into());
        }
    }
    if let Some(expected) = &case.png {
        let (again, _) = start(case, source, home)?;
        if expected.check(folder, source)? != expected.check(again.path(), source)? {
            return Err("a second run gave a different image".into());
        }
    }
    if let Some(expected) = &case.pdf {
        check_pdf(case, expected, source, home, (folder, output))?;
    }
    if is_for_all_formats(source) {
        check_formats(case, source, home)?;
    }
    Ok(())
}

fn is_for_all_formats(source: &Path) -> bool {
    source
        .parent()
        .is_some_and(|suite| suite.ends_with("corpus") || suite.ends_with("designs"))
}

/// Whether to leave out what a change to the Word renderer cannot affect. The mutation tests set it, as they run so many cases.
fn is_only_word() -> bool {
    env::var_os("MD_EXPORT_ONLY_WORD").is_some()
}

fn check_pdf(
    case: &Case,
    expected: &pdf::Expect,
    source: &Path,
    home: &Path,
    (folder, output): (&Path, &Output),
) -> Result<()> {
    let pdf = expected.read(folder, output)?;
    expected.check(&pdf)?;
    let (folder, output) = start(case, source, home)?;
    if pdf != expected.read(folder.path(), &output)? {
        return Err("a second run gave different bytes".into());
    }
    if expected.look {
        look::check(&pdf, source)?;
    }
    Ok(())
}

/// That of a case, with its suite.
fn name_of(source: &Path) -> String {
    let name = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let suite = source.parent().and_then(Path::file_name);
    format!("{}-{}", name(suite), name(source.file_name()))
}

/// Every page of the corpus must also work in the other formats, whatever that looks like, and say the same in each.
fn check_formats(case: &Case, source: &Path, home: &Path) -> Result<()> {
    if is_only_word() {
        return check_word(case, source, home);
    }
    let [html, pdf, word, png] =
        ["as.html", "as.pdf", "as.docx", "as.png"].map(|name| convert_to(name, case, source, home));
    let (html, pdf, word) = (html?, pdf?, word?);
    let start = name_of(source);
    docx::keep(&format!("{start}-as-word"), &word.data)?;
    if let Some(folder) = env::var_os("MD_EXPORT_KEEP") {
        for (made, ending) in [(&html, "html"), (&pdf, "pdf"), (&word, "docx")] {
            fs::write(
                Path::new(&folder).join(format!("{start}.{ending}")),
                &made.data,
            )?;
        }
    }
    let page = String::from_utf8(html.data)?;
    let expected = case.pdf.as_ref().map(|pdf| pdf.text.as_slice());
    let expected = expected.unwrap_or_default();
    html::check(&page)?;
    if case.approved_page {
        approved::compare_page(&page, source)?;
    }
    // Notes that only notes refer to come last, as on GitHub.
    if !source.ends_with("footnote-loops") {
        html::check_text(&page, expected)?;
    }
    // Pictures in Word hold the shapes of their text, so what the page has in pictures is not looked for.
    docx::check(&word.data, &html::outside_pictures(&page, expected)?)?;
    if case.docx.is_none() {
        docx::approve(&word.data, &case.approved_word, source)?;
    }
    let png = check_as_png(png, source)?;

    let files = agree::Files {
        html: (&page, &html.warnings),
        pdf: (&pdf.data, &pdf.warnings),
        word: (&word.data, &word.warnings),
        png: png.as_deref(),
    };
    let mut found = agree::differences(&files)?;
    let lost = agree::lost(&document(case, source)?, &page, &html.warnings)?;
    if !lost.is_empty() {
        found.push(format!("lost without a warning: {lost:?}"));
    }
    let name = source
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or_default();
    agree::leave_out_meant(name, "", &mut found);
    if found.is_empty() {
        return Ok(());
    }
    let fonts = pdf::fonts(&pdf.data)?;
    found.push(format!("PDF with {fonts:?} and:\n{}", pdf.warnings));
    Err(found.join("\n").into())
}

/// What `check_formats` says of Word.
fn check_word(case: &Case, source: &Path, home: &Path) -> Result<()> {
    let [html, word] = ["as.html", "as.docx"].map(|name| convert_to(name, case, source, home));
    let (html, word) = (html?, word?);
    let page = String::from_utf8(html.data)?;
    let expected = case.pdf.as_ref().map(|pdf| pdf.text.as_slice());
    let expected = html::outside_pictures(&page, expected.unwrap_or_default())?;
    docx::check(&word.data, &expected)?;
    if case.docx.is_none() {
        docx::approve(&word.data, &case.approved_word, source)?;
    }
    let html = (&*page, &*html.warnings);
    let mut found = agree::differences_in_word(html, (&word.data, &word.warnings))?;
    let name = source.file_name().and_then(OsStr::to_str);
    agree::leave_out_meant(name.unwrap_or_default(), "Word:", &mut found);
    if found.is_empty() {
        return Ok(());
    }
    Err(found.join("\n").into())
}

/// Two documents that are not the same, to see that a check which finds nothing elsewhere can find that.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Differing {
    one: String,
    other: String,
    found: Vec<String>,
}

fn finds(path: &Path) -> datatest_stable::Result<()> {
    let Differing { one, other, found } = toml::from_str(&fs::read_to_string(path)?)?;
    let folder = path.parent().ok_or("a case needs a directory")?;
    let home = tempfile::tempdir()?;
    let convert = |text: &str, name| {
        let case = Case::of(text);
        convert_to(name, &case, folder, home.path())
    };
    let html = convert(&one, "as.html")?;
    let page = String::from_utf8(html.data)?;
    let [pdf, word, png] = ["as.pdf", "as.docx", "as.png"].map(|name| convert(&other, name));
    let (pdf, word, png) = (pdf?, word?, png?);
    let actual = agree::differences(&agree::Files {
        html: (&page, &html.warnings),
        pdf: (&pdf.data, &pdf.warnings),
        word: (&word.data, &word.warnings),
        png: Some(&png.warnings),
    })?;
    let is_there = |start: &&String| actual.iter().any(|what| what.starts_with(&**start));
    match found.iter().find(|start| !is_there(start)) {
        Some(missing) => Err(format!("not found: {missing}\nonly: {actual:#?}").into()),
        None => Ok(()),
    }
}

/// The Markdown that a case converts.
fn document(case: &Case, source: &Path) -> Result<String> {
    let is_document =
        |arg: &&String| *arg == "-" || Path::new(arg).extension() == Some("md".as_ref());
    let name = case
        .args
        .iter()
        .find(is_document)
        .ok_or("a case without a document")?;
    if name == "-" {
        return Ok(case.stdin.clone());
    }
    if let Some(text) = case.files.get(name) {
        return Ok(text.clone());
    }
    let suite = source.parent().ok_or("a case is in a suite")?;
    let folder = if case.shared.contains(name) {
        suite
    } else {
        source
    };
    Ok(fs::read_to_string(folder.join(name))?)
}

/// An image, unless it is too long for one. Gives its warnings.
fn check_as_png(png: Result<Converted>, source: &Path) -> Result<Option<String>> {
    match png {
        Ok(png) => {
            if !source.ends_with("empty") {
                look::check_drawn(&png.data)?;
            }
            Ok(Some(png.warnings))
        }
        Err(error) if error.to_string().contains("the image would be too large") => Ok(None),
        Err(error) => Err(error),
    }
}

struct Converted {
    data: Vec<u8>,
    warnings: String,
}

/// Runs a case again for another output.
fn convert_to(name: &str, case: &Case, source: &Path, home: &Path) -> Result<Converted> {
    let mut args = case.args.clone();
    if let Some(at) = args.iter().position(|arg| arg == "-o") {
        args.drain(at..at + 2);
    }
    args.extend(["-o", name].map(Into::into));
    let (folder, output) = start_with(&args, case, source, home)?;
    let warnings = String::from_utf8_lossy(&output.stderr).into_owned();
    match fs::read(folder.path().join(name)) {
        Ok(data) => Ok(Converted { data, warnings }),
        Err(error) => Err(format!("{name}: {error}: {warnings}").into()),
    }
}

/// Makes the user config directory, with what the case has for it, and installs its fonts.
fn user_folder(home: &Path, source: &Path) -> Result<PathBuf> {
    let global = if cfg!(windows) {
        PathBuf::from(env::var_os("ProgramFiles").ok_or("ProgramFiles is not set")?)
    } else {
        "/etc".into()
    };
    let global = global.join("md-export");
    if global.exists() {
        let global = global.display();
        return Err(format!("{global} exists: move it away, as every case would use it").into());
    }

    let user = home.join(".config").join("md-export");
    fs::create_dir_all(&user)?;
    let given = source.join("user");
    if given.is_dir() {
        copy(&given, &user)?;
    }
    let given = source.join("fonts");
    if given.is_dir() {
        let installed = home.join(if cfg!(windows) {
            "data/md-export/fonts"
        } else {
            "data/md-export-fonts"
        });
        fs::create_dir_all(&installed)?;
        copy(&given, &installed)?;
    }
    Ok(user)
}

/// The output, with `USER/` for the user config directory and `HERE` for the current one, which differ each time.
fn shown(output: &[u8], user: &Path, here: &Path) -> String {
    let user = user.join(""); // ends it with a separator
    let here = here.display().to_string();
    let here = here.strip_prefix(r"\\?\").unwrap_or(&here); // on Windows
    let text = String::from_utf8_lossy(output).replace(here, "HERE");
    let user = user.display().to_string();
    let mut parts = text.split(&user);
    let start = parts.next().unwrap_or_default().to_owned();
    parts.fold(start, |text, part| {
        let end = part.find([' ', ':', '\n']).unwrap_or(part.len());
        let (path, rest) = part.split_at(end);
        text + "USER/" + &path.replace(MAIN_SEPARATOR, "/") + rest
    })
}

/// Runs the binary in a copy of the case's directory.
fn start(case: &Case, source: &Path, home: &Path) -> Result<(TempDir, Output)> {
    start_with(&case.args, case, source, home)
}

fn start_with(
    args: &[String],
    case: &Case,
    source: &Path,
    home: &Path,
) -> Result<(TempDir, Output)> {
    let binary =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let folder = tempfile::tempdir()?;
    copy(source, folder.path())?;
    for (name, text) in &case.files {
        let path = folder.path().join(name);
        fs::create_dir_all(path.parent().ok_or("a file needs a name")?)?;
        fs::write(path, text)?;
    }
    for name in &case.shared {
        let suite = source.parent().ok_or("a case is in a suite")?;
        fs::copy(suite.join(name), folder.path().join(name))?;
    }
    for (name, target) in &case.links {
        link(Path::new(target), &folder.path().join(name))?;
    }
    for directory in &case.trust {
        let output = command(&binary, home, folder.path())
            .args(["trust", "add", directory])
            .output()?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr);
            return Err(format!("cannot trust {directory}: {message}").into());
        }
    }
    let mut child = command(&binary, home, folder.path())
        .args(args)
        .env("SOURCE_DATE_EPOCH", "1769850000") // 2026-01-31T09:00:00Z
        .envs(&case.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Closing it fails if the program ended without reading, which is not a problem.
    let _ = child
        .stdin
        .take()
        .map(|mut stdin| stdin.write_all(case.stdin.as_bytes()));
    Ok((folder, child.wait_with_output()?))
}

/// The binary with nothing from the user config directory of whoever runs the tests.
fn command(binary: &OsStr, home: &Path, folder: &Path) -> Command {
    let mut command = Command::new(binary);
    command
        .env_remove("MD_EXPORT_CONFIG")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("APPDATA", home.join(".config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("LOCALAPPDATA", home.join("data"))
        .current_dir(folder);
    command
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir(&to)?;
            copy(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), to)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn link(target: &Path, name: &Path) -> Result<()> {
    Ok(std::os::unix::fs::symlink(target, name)?)
}

#[cfg(windows)]
fn link(target: &Path, name: &Path) -> Result<()> {
    // Windows does not follow a link whose target has forward slashes.
    let target: std::path::PathBuf = target.components().collect();
    Ok(std::os::windows::fs::symlink_file(target, name)?)
}

fn check(name: &str, actual: &str, expected: &[String]) -> Result<()> {
    if expected.is_empty() && !actual.is_empty() {
        return Err(format!("{name} should be empty:\n{actual}").into());
    }
    match expected.iter().find(|text| !actual.contains(*text)) {
        Some(missing) => Err(format!("{name} lacks {missing:?}:\n{actual}").into()),
        None => Ok(()),
    }
}

datatest_stable::harness! {
    { test = run, root = "cases", pattern = r"case\.toml$" },
    { test = random::run, root = "random", pattern = r"\.toml$" },
    { test = finds, root = "cases-that-differ", pattern = r"\.toml$" },
}
