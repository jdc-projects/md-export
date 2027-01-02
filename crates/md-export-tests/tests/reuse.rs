//! Plugins take one document after another, and what they keep from one must not show in the next.

use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

type Result<T = ()> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// Each leaves something behind that the next would show, if the plugin kept it.
const LEFT_BEHIND: [&str; 12] = [
    "$$\\def\\mine{x^2} \\mine$$",
    "$$\\renewcommand{\\alpha}{q} \\alpha$$",
    "$$\\alpha + \\text{$\\beta$}$$",
    "$$a \\tag{1}\\label{one}$$",
    "$$b \\tag{2}\\label{one}$$\n\n$$\\ref{one}$$",
    "```mermaid\n---\nconfig:\n  theme: dark\n---\nflowchart LR\n  a --> b\n```",
    "```mermaid\nflowchart LR\n  a --> b\n```",
    "```mermaid\nsequenceDiagram\n  autonumber\n  a ->> b: c\n```",
    "```mermaid\nsequenceDiagram\n  a ->> b: c\n```",
    "```vega-lite\n{ \"data\": { \"values\": [{ \"a\": 1 }, { \"a\": 2 }] }, \"mark\": \"bar\", \"encoding\": { \"x\": { \"field\": \"a\" }, \"color\": { \"field\": \"a\", \"type\": \"quantitative\" } } }\n```",
    "```vega-lite\n{ \"data\": { \"values\": [{ \"a\": 3 }, { \"a\": 4 }] }, \"mark\": { \"type\": \"area\", \"clip\": true }, \"encoding\": { \"x\": { \"field\": \"a\" }, \"color\": { \"field\": \"a\", \"type\": \"quantitative\" } } }\n```",
    "# Title\n\nA note[^1] and a [link](#title), and [another](https://example.com).\n\n![Dot](dot.svg)\n\n[^1]: Here.",
];
const DOT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><circle cx="4" cy="4" r="4"/></svg>"#;

#[test]
fn html() -> Result {
    check("html")
}

#[test]
fn pdf() -> Result {
    check("pdf")
}

#[test]
fn word() -> Result {
    check("docx")
}

/// As macOS allows only 256. Every plugin has work in every document, and many documents are converted at once.
#[cfg(unix)]
#[test]
fn few_open_files_are_enough_for_all_plugins() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let all = write_documents(folder)?;
    let mut text = String::new();
    for document in &all {
        text += &fs::read_to_string(folder.join(document))?;
        text += "\n\n";
    }
    // Each plugin's own sample once is enough.
    let text = text.replace(LEFT_BEHIND[11], "");
    fs::create_dir(folder.join("many"))?;
    for number in 0..40 {
        let text = format!("{text}\n\nDocument {number} :tada:\n");
        fs::write(folder.join(format!("many/{number}.md")), text)?;
    }
    let config = format!(
        "{{ version: 1, plugins: {{ {} }}, jobs: {{ all: {{ files: ['many/*.md'], output: out, mode: files, format: docx }} }} }}",
        all_plugins()?
    );
    fs::write(folder.join("md-export.yaml"), config)?;
    let binary =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let output = Command::new("sh")
        .args(["-c", r#"ulimit -n 256 && exec "$@""#, "sh"])
        .arg(binary)
        .args(["run", "all"])
        .current_dir(folder)
        .env("MD_EXPORT_AT_ONCE", "16")
        .output()?;
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    Ok(())
}

/// The same bytes from one process for all, in two orders, as from one for each.
fn check(format: &str) -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    fs::write(folder.join("dot.svg"), DOT)?;
    let documents = write_documents(folder)?;
    let alone = convert_alone(folder, &documents, format)?;

    let backwards: Vec<_> = documents.iter().rev().cloned().collect();
    for (name, documents) in [("forwards", &documents), ("backwards", &backwards)] {
        for (place, document) in documents.iter().enumerate() {
            fs::create_dir_all(folder.join(name))?;
            fs::copy(
                folder.join(document),
                folder.join(name).join(format!("{place:03}.md")),
            )?;
        }
        fs::copy(folder.join("dot.svg"), folder.join(name).join("dot.svg"))?;
        let out = format!("{name}-out");
        run(folder, &format!("{name}/*.md"), &out, format)?;
        for (place, document) in documents.iter().enumerate() {
            let file = format!("{out}/{name}/{place:03}.{format}");
            let file = [file, format!("{out}/{place:03}.{format}")]
                .into_iter()
                .map(|file| folder.join(file))
                .find(|file| file.exists())
                .ok_or("no output")?;
            let text = fs::read_to_string(folder.join(document))?;
            assert!(fs::read(file)? == alone[document], "{name}: {text}");
        }
    }
    Ok(())
}

/// Settings that turn on those that are off by themselves.
fn all_plugins() -> Result<String> {
    let mut all = String::new();
    for plugin in fs::read_dir(plugins())? {
        let manifest = fs::read_to_string(plugin?.path().join("md-export-plugin.yaml"));
        let manifest = manifest.unwrap_or_default();
        if manifest.contains("\nenabled: false\n") {
            let name = manifest
                .lines()
                .find_map(|line| line.strip_prefix("name: "));
            write!(all, "{}: {{ enabled: true }}, ", name.ok_or("no name")?)?;
        }
    }
    Ok(all)
}

fn plugins() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins")
}

/// Those that leave something behind, with the samples of our plugins between them.
fn write_documents(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut samples = vec![];
    for plugin in fs::read_dir(plugins())? {
        let sample = plugin?.path().join("sample.md");
        // Those of some need files beside them.
        let text = fs::read_to_string(sample).unwrap_or_default();
        if !text.contains("file:") && !text.contains("url") {
            samples.push(text);
        }
    }
    samples.sort();
    let texts = LEFT_BEHIND.map(ToString::to_string).into_iter();
    let texts = texts.chain(samples).chain(LEFT_BEHIND.map(Into::into));
    let mut names = vec![];
    for (place, text) in texts.enumerate() {
        let name = PathBuf::from(format!("{place:03}.md"));
        fs::write(folder.join(&name), text)?;
        names.push(name);
    }
    Ok(names)
}

fn convert_alone(
    folder: &Path,
    documents: &[PathBuf],
    format: &str,
) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let convert = |document: &PathBuf| -> Result<(PathBuf, Vec<u8>)> {
        let name = document.display().to_string();
        let out = format!("alone/{name}");
        run(folder, &name, &out, format)?;
        let made = folder.join(out).join(document).with_extension(format);
        Ok((document.clone(), fs::read(made)?))
    };
    let share = documents.len().div_ceil(4);
    thread::scope(|scope| {
        let parts: Vec<_> = documents
            .chunks(share)
            .map(|part| scope.spawn(|| part.iter().map(convert).collect::<Result<Vec<_>>>()))
            .collect();
        let mut all = BTreeMap::new();
        for part in parts {
            all.extend(part.join().map_err(|_| "a thread failed")??);
        }
        Ok(all)
    })
}

/// One file at a time, so that one process of each plugin gets them all.
fn run(folder: &Path, files: &str, out: &str, format: &str) -> Result {
    let plugins = all_plugins()?;
    let config = format!(
        "{{ version: 1, plugins: {{ {plugins} }}, jobs: {{ all: {{ files: ['{files}'], output: '{out}', mode: files, format: {format} }} }} }}"
    );
    let path = folder.join(format!("{}.yaml", out.replace('/', "-")));
    fs::write(&path, config)?;
    let binary =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let output = Command::new(binary)
        .args(["run", "all", "-vv", "--config"])
        .arg(path)
        .current_dir(folder)
        .env("MD_EXPORT_AT_ONCE", "1")
        .env("SOURCE_DATE_EPOCH", "1700000000")
        .output()?;
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{files}: {log}");
    // Else a plugin that fails with its second document would not show.
    assert!(!log.contains("asked again"), "{files}: {log}");
    Ok(())
}

/// It cannot get another document, but goes on running.
#[test]
fn a_plugin_that_closes_its_input_early_is_not_asked_again() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    fs::create_dir(folder.join("early"))?;
    let manifest = "{ contract: 1, name: early, kind: transform, reuse: true, timeout: 20s, command: [python, early.py], match: [{ type: code, lang: x }] }";
    fs::write(folder.join("early/md-export-plugin.yaml"), manifest)?;
    let script = r#"
import json, os, re, time
start = os.read(0, 20000)
os.close(0)
id = re.search(rb'"id":"([^"]+)"', start)[1].decode()
nodes = [{'type': 'paragraph', 'children': [{'type': 'text', 'value': 'Early'}]}]
print(json.dumps({'contract': 1, 'replacements': [{'id': id, 'nodes': nodes}]}), flush=True)
time.sleep(60)
"#;
    fs::write(folder.join("early/early.py"), script)?;
    let config = "{ version: 1, plugins: { early: { path: ./early } }, jobs: { all: { files: ['*.md'], output: out, mode: files, format: html } } }";
    fs::write(folder.join("md-export.yaml"), config)?;
    let long = "word ".repeat(600_000);
    for name in ["a.md", "b.md"] {
        fs::write(folder.join(name), format!("```x\n{name} {long}\n```\n"))?;
    }
    let start = Instant::now();
    let binary = env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set")?;
    for args in [&["trust", "add", "."][..], &["run", "all"]] {
        let output = Command::new(&binary)
            .args(args)
            .current_dir(folder)
            .env("HOME", folder)
            .env("XDG_CONFIG_HOME", folder.join("settings"))
            .env("APPDATA", folder.join("settings"))
            .env("MD_EXPORT_AT_ONCE", "1")
            .output()?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert!(start.elapsed() < Duration::from_secs(15), "it waited");
    for name in ["out/a.html", "out/b.html"] {
        assert!(fs::read_to_string(folder.join(name))?.contains("Early"));
    }
    Ok(())
}
