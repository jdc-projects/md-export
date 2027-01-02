//! What a job leaves when an output cannot be replaced, and with very many jobs or files.

use std::{
    env,
    error::Error,
    fmt::Write,
    fs,
    io::Read,
    path::Path,
    process::{Command, Output},
    time::{Duration, Instant},
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn run(folder: &Path, args: &[&str]) -> Result<Output> {
    let binary =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    Ok(Command::new(binary)
        .args(args)
        .current_dir(folder)
        .output()?)
}

/// Linux lets only root keep a file from being replaced.
#[cfg(not(target_os = "linux"))]
#[test]
fn a_job_that_cannot_replace_an_output_leaves_the_others() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let config = "{ version: 1, jobs: { a: { files: ['**/*.md'], output: out, mode: files } } }";
    fs::create_dir_all(folder.join("new"))?;
    fs::create_dir(folder.join("out"))?;
    for (name, text) in [
        ("md-export.yaml", config),
        ("a.md", "A"),
        ("b.md", "B"),
        ("new/0.md", "0"),
        ("z.md", "Z"),
        ("out/a.pdf", "earlier a"),
        ("out/z.pdf", "earlier z"),
    ] {
        fs::write(folder.join(name), text)?;
    }
    let locked = folder.join("out/z.pdf");
    let lock = lock(&locked)?;
    let output = run(folder, &["run", "a"])?;
    unlock(lock)?;

    let stderr = String::from_utf8(output.stderr)?;
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let mut left = vec![];
    for entry in fs::read_dir(folder.join("out"))? {
        let path = entry?.path();
        left.push((
            path.file_name().unwrap().to_owned(),
            fs::read_to_string(path)?,
        ));
    }
    left.sort();
    let expected = [("a.pdf", "earlier a"), ("z.pdf", "earlier z")];
    assert_eq!(
        left,
        expected.map(|(name, text)| (name.into(), text.into()))
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn lock(path: &Path) -> Result<&Path> {
    flag(path, "uchg")?;
    Ok(path)
}

#[cfg(target_os = "macos")]
fn unlock(path: &Path) -> Result {
    flag(path, "nouchg")
}

#[cfg(target_os = "macos")]
fn flag(path: &Path, flag: &str) -> Result {
    let status = Command::new("chflags").arg(flag).arg(path).status()?;
    if status.success() {
        Ok(())
    } else {
        Err("chflags failed".into())
    }
}

/// As a viewer does.
#[cfg(windows)]
fn lock(path: &Path) -> Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    let mut options = fs::OpenOptions::new();
    Ok(options.read(true).share_mode(FILE_SHARE_READ).open(path)?)
}

#[cfg(windows)]
#[expect(clippy::unnecessary_wraps, reason = "it can fail elsewhere")]
fn unlock(lock: fs::File) -> Result {
    drop(lock);
    Ok(())
}

/// Both once took minutes, and gigabytes of memory.
#[test]
fn many_jobs_and_files_take_little_time() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let mut config = String::from("version: 1\njobs:\n");
    config +=
        "  all: { files: ['*.md'], output: ., mode: files, options: { pdf: { paper: a0000 } } }\n";
    for index in 0..3000 {
        writeln!(config, "  j{index}: {{ files: [0.md], output: a.zip }}")?;
        fs::write(folder.join(format!("{index}.md")), "A")?;
    }
    fs::write(folder.join("md-export.yaml"), config)?;
    let start = Instant::now();
    let output = run(folder, &["run", "all"])?;
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("jobs.all.options.pdf.paper"), "{stderr}");
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
    Ok(())
}

/// The first takes the longest, and so ends after others.
#[test]
fn messages_are_in_the_order_of_the_files() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let config = "{ version: 1, jobs: { all: { files: ['*.md'], output: out.zip } } }";
    fs::write(folder.join("md-export.yaml"), config)?;
    let mut expected = vec![];
    for index in 10..40 {
        let name = format!("{index}.md");
        let long = "Text. ".repeat(if index == 10 { 30_000 } else { 1 });
        let (wrong, said) = if index % 3 == 0 {
            ("![](gone.png)", " ERROR")
        } else {
            ("<u>x", " WARN")
        };
        fs::write(folder.join(&name), format!("{wrong}\n\n{long}\n"))?;
        expected.push(format!("{said} {name}:"));
    }
    expected.push(" ERROR all: nothing written, as 10 of 30 documents failed".into());
    let output = run(folder, &["run", "all"])?;
    let stderr = String::from_utf8(output.stderr)?;
    let said: Vec<_> = stderr.lines().collect();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(said.len(), expected.len(), "{stderr}");
    for (said, expected) in said.iter().zip(&expected) {
        assert!(
            said.trim_start().starts_with(expected.trim_start()),
            "{said}, not {expected}"
        );
    }
    Ok(())
}

/// Only Linux has such names.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_unicode_is_an_error() -> Result {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let config = "{ version: 1, jobs: { a: { files: ['*.md'], output: a.zip } } }";
    fs::write(folder.join("md-export.yaml"), config)?;
    fs::write(folder.join(OsStr::from_bytes(b"a\xff.md")), "A")?;
    let output = run(folder, &["run", "a"])?;
    let stderr = String::from_utf8(output.stderr)?;
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("its name is not Unicode"), "{stderr}");
    Ok(())
}

#[test]
fn each_format_runs_the_way_its_language_does() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let job = |format| {
        format!("{format}: {{ files: ['*.md'], output: {format}, mode: files, format: {format} }}")
    };
    let jobs = ["docx", "html", "png"].map(job).join(", ");
    let config = format!("{{ version: 1, jobs: {{ {jobs} }} }}");
    fs::write(folder.join("md-export.yaml"), config)?;
    let backwards = [
        "AR", "ar-EG", "ar-arb", "ckb-Yezi", "pes", "pnb", "az-Arab", "dv", "fa", "ff-Adlm", "he",
        "iw", "ks", "mid", "nqo", "pa-PK", "rhg-Rohg", "sam", "syr", "ur", "ur-Aran", "yi",
    ];
    let forwards = [
        "az",
        "en",
        "ja",
        "ks-Deva",
        "no-such-language-as-this",
        "pa",
        "ur-Latn",
        "xx",
    ];
    for language in backwards.iter().chain(&forwards) {
        let text = format!("---\nlang: {language}\n---\nText\n\n| |\n|-|\n| |\n");
        fs::write(folder.join(format!("{language}.md")), text)?;
    }
    for job in ["docx", "html", "png"] {
        let output = run(folder, &["run", job])?;
        let stderr = String::from_utf8(output.stderr)?;
        assert!(output.status.success(), "{stderr}");
    }
    for language in backwards.iter().chain(&forwards) {
        let file = fs::File::open(folder.join(format!("docx/{language}.docx")))?;
        let mut styles = String::new();
        zip::ZipArchive::new(file)?
            .by_name("word/styles.xml")?
            .read_to_string(&mut styles)?;
        let page = fs::read_to_string(folder.join(format!("html/{language}.html")))?;
        let picture = image::open(folder.join(format!("png/{language}.png")))?.to_luma8();
        let dark = picture
            .enumerate_pixels()
            .filter(|(.., pixel)| pixel.0[0] < 100);
        let middle = picture.width() / 2;
        let is_backwards = [
            styles.contains("<w:bidi/>"),
            page.contains(" dir=\"rtl\""),
            dark.map(|(x, ..)| x).min().ok_or("nothing drawn")? > middle,
        ];
        assert_eq!(
            is_backwards,
            [backwards.contains(language); 3],
            "{language}"
        );
    }
    Ok(())
}

/// A plugin may draw for many documents, and what it drew before must not change the next.
#[test]
fn charts_are_the_same_in_each_document() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let config = "{ version: 1, plugins: { charts: { enabled: true } }, \
        jobs: { all: { files: ['*.md'], output: out, mode: files, format: html } } }";
    // Gradients and what is cut have names, which Vega counts.
    let chart = r#"{
  "data": { "values": [{ "a": 1 }, { "a": 2 }] },
  "mark": { "type": "bar", "clip": true, "color": { "gradient": "linear", "stops": [{ "offset": 0, "color": "red" }, { "offset": 1, "color": "blue" }] } },
  "encoding": { "x": { "field": "a", "type": "quantitative" } }
}"#;
    fs::write(folder.join("md-export.yaml"), config)?;
    for number in 0..8 {
        let page = format!("```vega-lite\n{chart}\n```\n");
        fs::write(folder.join(format!("{number}.md")), page)?;
    }
    let output = run(folder, &["run", "all"])?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let drawn = |number: usize| -> Result<String> {
        let page = fs::read_to_string(folder.join(format!("out/{number}.html")))?;
        let (_, picture) = page.split_once("data:image").ok_or("no chart")?;
        Ok(picture.split('"').next().unwrap_or_default().into())
    };
    for number in 1..8 {
        assert_eq!(drawn(number)?, drawn(0)?, "{number}");
    }
    Ok(())
}

/// Files that each include another twice would otherwise take all the memory.
#[test]
fn what_files_bring_in_has_a_limit() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let config = "{ version: 1, plugins: { includes: { enabled: true } } }";
    fs::write(folder.join("md-export.yaml"), config)?;
    let long = "x\n".repeat(3_500_000);
    fs::write(folder.join("long.txt"), &long)?;
    fs::write(folder.join("long.md"), format!("```text\n{long}```\n"))?;
    for name in ["long.txt", "long.md"] {
        let include = format!("```include\nfile: {name}\n```\n\n");
        fs::write(folder.join("page.md"), include.repeat(3))?;
        let output = run(folder, &["convert", "page.md", "-o", "page.html"])?;
        let stderr = String::from_utf8(output.stderr)?;
        assert_eq!(output.status.code(), Some(1), "{stderr}");
        let expected = "brings in more than 20 million characters";
        assert!(stderr.contains(expected), "{name}: {stderr}");
    }
    Ok(())
}
