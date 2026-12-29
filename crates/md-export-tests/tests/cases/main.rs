mod docx;
mod html;
mod look;
mod made;
mod pdf;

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

#[derive(Deserialize)]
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
    expect: Expect,
    pdf: Option<pdf::Expect>,
    html: Option<html::Expect>,
    docx: Option<docx::Expect>,
    png: Option<look::Expect>,
}

#[derive(Deserialize)]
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

    if case.unix_only && !cfg!(unix) {
        return Ok(());
    }

    let home = tempfile::tempdir()?;
    let user = user_folder(home.path(), source)?;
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
        if expected.check(folder)? != expected.check(again.path())? {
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
    if source
        .parent()
        .is_some_and(|suite| suite.ends_with("corpus") || suite.ends_with("designs"))
    {
        let page = check_as_html(case, source, home)?;
        check_as_png(case, source, home)?;
        check_as_docx(case, source, home, &page)?;
    }
    Ok(())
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

/// Every page of the corpus must also work as HTML, whatever that looks like.
fn check_as_html(case: &Case, source: &Path, home: &Path) -> Result<String> {
    let page = String::from_utf8(convert_to("as.html", case, source, home)?)?;
    html::check(&page)?;
    // Notes that only notes refer to come last, as on GitHub.
    if source.ends_with("footnote-loops") {
        return Ok(page);
    }
    let expected = case.pdf.as_ref().map(|pdf| pdf.text.as_slice());
    html::check_text(&page, expected.unwrap_or_default())?;
    Ok(page)
}

/// And in Word, whose pictures hold the shapes of their text, so what `page` has in pictures is not looked for.
fn check_as_docx(case: &Case, source: &Path, home: &Path, page: &str) -> Result<()> {
    let file = convert_to("as.docx", case, source, home)?;
    let expected = case.pdf.as_ref().map(|pdf| pdf.text.as_slice());
    let expected = html::outside_pictures(page, expected.unwrap_or_default())?;
    docx::check(&file, &expected)
}

/// And as an image, unless it is too long for one.
fn check_as_png(case: &Case, source: &Path, home: &Path) -> Result<()> {
    match convert_to("as.png", case, source, home) {
        Ok(_) if source.ends_with("empty") => Ok(()),
        Ok(image) => look::check_drawn(&image),
        Err(error) if error.to_string().contains("the image would be too large") => Ok(()),
        Err(error) => Err(error),
    }
}

/// Runs a case again for another output.
fn convert_to(name: &str, case: &Case, source: &Path, home: &Path) -> Result<Vec<u8>> {
    let mut args = case.args.clone();
    args.truncate(
        args.iter()
            .position(|arg| arg == "-o")
            .unwrap_or(args.len()),
    );
    args.extend(["-o", name].map(Into::into));
    let (folder, output) = start_with(&args, case, source, home)?;
    fs::read(folder.path().join(name)).map_err(|error| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        format!("{name}: {error}: {stderr}").into()
    })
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
}
