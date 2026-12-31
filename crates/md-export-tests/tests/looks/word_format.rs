//! Word files by the rules of the format itself, as Microsoft's validator knows them. Our own rules, in `cases/docx`, know what
//! else Word repairs or refuses.

use std::sync::OnceLock;

use super::*;

/// What the names of the files start with, by what made them.
const SOURCES: [&str; 8] = [
    "cli-",
    "contract-",
    "corpus-",
    "designs-",
    "docx-",
    "examples-",
    "fonts-",
    "jobs-",
];

/// What Word takes though the rules do not allow it, or what they get wrong.
const MEANT: &Meant = &[];

/// Of all Word files that the tests and examples make.
#[test]
#[ignore = "needs a container and files: use `mise run test-looks`"]
fn word_format() -> Result {
    let folder = env::var_os("MD_EXPORT_KEEP_WORD").ok_or("MD_EXPORT_KEEP_WORD is not set")?;
    let folder = PathBuf::from(folder).canonicalize()?;
    let names = names(&folder, ".docx")?;
    let has = |start: &str| names.iter().any(|name| name.starts_with(start));
    // Those of `test-random` are only random. Otherwise, one that is missing would go unnoticed.
    let missing = SOURCES.iter().find(|start| !has(start));
    if let Some(start) =
        missing.filter(|_| !has("random-") || SOURCES.iter().any(|start| has(start)))
    {
        return Err(format!("there are no files called {start}…").into());
    }
    let mut wrong = mistakes(&folder)?;
    leave_out_meant(MEANT, &mut wrong);
    // One is enough to repeat it.
    let random = wrong.iter().find_map(|what| {
        let (name, _) = what.split_once(':')?;
        fs::read_to_string(folder.join(format!("{name}.txt"))).ok()
    });
    wrong.extend(random.map(|document| format!("the first random document is:\n{document}")));
    result(&wrong)
}

/// What is wrong with the Word files of a folder, after their names.
fn mistakes(folder: &Path) -> Result<Vec<String>> {
    // The tests here run at the same time.
    static PROGRAM: OnceLock<std::result::Result<PathBuf, String>> = OnceLock::new();
    let program = PROGRAM.get_or_init(|| validator().map_err(|error| error.to_string()));
    let program = program.as_ref().map_err(Clone::clone)?;
    let output = container()?
        .arg("--volume")
        .arg(format!("{}:/validator:ro", program.display()))
        .arg("--volume")
        .arg(format!("{}:/files:ro", folder.display()))
        .arg(image("word-format")?)
        .args(["dotnet", "/validator/validate.dll", "/files"])
        .output()?;
    if !output.status.success() {
        return Err(described(&output).into());
    }
    let mut lines: Vec<String> = str::from_utf8(&output.stdout)?
        .lines()
        .map(Into::into)
        .collect();
    let expected = format!("{} files", names(folder, ".docx")?.len());
    if lines.pop() != Some(expected) {
        return Err("not all files were checked".into());
    }
    Ok(lines)
}

/// The folder of the validator, which is built if its source has changed. Only that needs a network.
fn validator() -> Result<PathBuf> {
    let source = Path::new("looks/word-format").canonicalize()?;
    let mut all = image("word-format")?;
    for name in ["Program.cs", "packages.lock.json", "validate.csproj"] {
        all += &fs::read_to_string(source.join(name))?;
    }
    let made = Path::new(env!("CARGO_TARGET_TMPDIR")).join("word-format");
    let folder = made.join(&md_export_tests::checksum(all)[..16]);
    if folder.join("done").is_file() {
        return Ok(folder);
    }
    fs::create_dir_all(&folder)?;
    let output = container_on("bridge")?
        .args(["--user", "0", "--volume"])
        .arg(format!("{}:/source:ro", source.display()))
        .arg("--volume")
        .arg(format!("{}:/validator", folder.canonicalize()?.display()))
        .arg(image("word-format")?)
        .args([
            "sh",
            "-c",
            "cp -R /source /tmp/build && cd /tmp/build && dotnet restore --locked-mode && dotnet publish --no-restore --output /validator",
        ])
        .output()?;
    if !output.status.success() {
        return Err(described(&output).into());
    }
    fs::write(folder.join("done"), "")?;
    Ok(folder)
}

#[test]
#[ignore = "needs a container: use `mise run test-looks`"]
fn mistakes_in_the_word_format_are_found() -> Result {
    let folder = tempfile::tempdir()?;
    let cases = [
        ("fine", "<w:p><w:r><w:t>One</w:t></w:r></w:p>", ""),
        (
            "value",
            r#"<w:p><w:pPr><w:jc w:val="middle"/></w:pPr></w:p>"#,
            "value: /word/document.xml /w:document[1]/w:body[1]/w:p[1]/w:pPr[1]/w:jc[1]: ",
        ),
        (
            "order",
            "<w:p><w:r><w:t>One</w:t><w:rPr><w:b/></w:rPr></w:r></w:p>",
            "order: /word/document.xml /w:document[1]/w:body[1]/w:p[1]/w:r[1]: ",
        ),
        (
            "colour",
            r#"<w:p><w:r><w:rPr><w:color w:val="red"/></w:rPr><w:t>One</w:t></w:r></w:p>"#,
            "colour: /word/document.xml /w:document[1]/w:body[1]/w:p[1]/w:r[1]/w:rPr[1]/w:color[1]: ",
        ),
        (
            "unknown",
            "<w:p><w:r><w:text>One</w:text></w:r></w:p>",
            "unknown: /word/document.xml /w:document[1]/w:body[1]/w:p[1]/w:r[1]: ",
        ),
    ];
    for (name, body, _) in cases {
        write_word(folder.path(), name, body)?;
    }
    fs::write(folder.path().join("no-file.docx"), "text")?;
    let wrong = mistakes(&folder.path().canonicalize()?)?;
    for (name, expected) in cases
        .map(|(name, _, expected)| (name, expected))
        .into_iter()
        .chain([("no-file", "no-file: ")])
    {
        let mut of_file = wrong.iter().filter(|what| what.starts_with(name));
        assert_eq!(of_file.clone().next().is_none(), expected.is_empty());
        assert!(of_file.all(|what| what.starts_with(expected)), "{wrong:?}");
    }
    Ok(())
}
