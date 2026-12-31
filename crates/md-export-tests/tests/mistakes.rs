//! What md-export says of mistakes in the files that people write: designs, and the manifests of plugins.

use std::{env, error::Error, fs, path::Path, process::Command};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// What is wrong when this config is used. It must be the user's mistake or a plugin's.
fn said(folder: &Path, config: &str) -> Result<String> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    fs::write(folder.join("page.md"), "Text\n")?;
    fs::write(folder.join("config.yaml"), config)?;
    let output = Command::new(program)
        .args(["convert", "page.md", "-o", "page.html"])
        .args(["--config", "config.yaml"])
        .current_dir(folder)
        .env("XDG_CONFIG_HOME", folder)
        .env("APPDATA", folder)
        .output()?;
    let said = String::from_utf8(output.stderr)?;
    if !matches!(output.status.code(), Some(2 | 3)) || folder.join("page.html").exists() {
        return Err(format!("{:?}: {said}", output.status).into());
    }
    Ok(said.trim_end().into())
}

/// Each is a file with the end of what must be said of it.
fn check(file: &str, config: &str, start: &str, mistakes: &[(&str, &str)]) -> Result {
    let mut wrong = vec![];
    for (text, expected) in mistakes {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join(file);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        fs::write(path, format!("{start}{text}"))?;
        let said = said(folder.path(), config)?;
        if !said.ends_with(expected) || said.lines().count() != 1 {
            wrong.push(format!("{text}: {said}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

const DESIGN: &str = "{ version: 1, design: ./own }";

#[test]
fn mistakes_in_a_design_say_what_to_write() -> Result {
    let is_wrong = [
        (
            "logo: 3",
            "logo: must be a file, a table with `file`, or false",
        ),
        (
            "logo: { file: /logo.svg }",
            "logo: /logo.svg: outside the folder",
        ),
        (
            "logo: { file: a.svg, wide: 1 }",
            "logo.wide: unknown, expected one of `file`, `alt`, `height`",
        ),
        (
            "header: text",
            "header: must be a table with `left`, `middle` and `right`, or false",
        ),
        (
            "header: { left: 3 }",
            "header.left: invalid type: integer `3`, expected a string",
        ),
        (
            "primary: { light: '#111111' }",
            "primary: a colour in two parts needs `light` and `dark`, and nothing else",
        ),
        (
            "page: { margin: 20px }",
            "page.margin: \"20px\" is not a length in mm, cm, in or pt, such as \"20mm\"",
        ),
        (
            "page: { margin: -1mm }",
            "page.margin: \"-1mm\" is not a length in mm, cm, in or pt, such as \"20mm\"",
        ),
        (
            "extends: [a]",
            "extends: expected a name, a path or a table with `git`, not an array",
        ),
        (
            "tables: { lines: some }",
            "tables.lines: unknown variant `some`, expected one of `all`, `rows`, `ends`, `none`",
        ),
        (
            "body: { lead: { size: big } }",
            "body.lead.size: invalid type: string \"big\", expected a number",
        ),
        (
            "body: { lead: 3 }",
            "body.lead: invalid type: integer `3`, expected a table of settings",
        ),
        (
            "headings: { 7: { size: 1 } }",
            "headings.7: unknown, expected one of `1`, `2`, `3`, `4`, `5`, `6`",
        ),
    ];
    check("own/design.yaml", DESIGN, "version: 1\n", &is_wrong)?;
    let versions = [
        ("version: 2", "version: 2 is not supported, only 1"),
        ("primary: '#111111'", "version: missing; add `version: 1`"),
    ];
    check("own/design.yaml", DESIGN, "", &versions)
}

#[test]
fn every_section_of_a_design_names_what_is_wrong() -> Result {
    let is_wrong = [
        (
            "boxes: { radius: big }",
            "boxes.radius: \"big\" is not a length in mm, cm, in or pt, such as \"20mm\"",
        ),
        (
            "tables: { header: { fill: 3 } }",
            "tables.header.fill: 3 is not a colour: it must be like \"#0969da\", one of primary, secondary, accent, text, quiet, line, soft, page, or one of the first three with -light or -dark",
        ),
        ("header: true", "header: must be a table, or false"),
        (
            "code: { radius: big }",
            "code.radius: \"big\" is not a length in mm, cm, in or pt, such as \"20mm\"",
        ),
        (
            "subtitle: { size: big }",
            "subtitle.size: invalid type: string \"big\", expected a number",
        ),
        (
            "quotes: { indent: big }",
            "quotes.indent: invalid type: string \"big\", expected a number",
        ),
        (
            "above_title: { left: 3 }",
            "above_title.left: invalid type: integer `3`, expected a string",
        ),
        (
            "logo: ''",
            "logo: must be a file, a table with `file`, or false",
        ),
        (
            "captions: { size: big }",
            "captions.size: invalid type: string \"big\", expected a number",
        ),
    ];
    check("own/design.yaml", DESIGN, "version: 1\n", &is_wrong)
}

#[test]
fn a_design_that_cannot_be_read_says_why() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let file = folder.join("own/design.yaml");
    fs::create_dir_all(&file)?;
    let found = said(folder, DESIGN)?;
    assert!(found.ends_with("not an ordinary file"), "{found}");
    fs::remove_dir(&file)?;
    fs::write(&file, "#".repeat(1024 * 1024 + 1))?;
    let found = said(folder, DESIGN)?;
    assert!(found.ends_with("larger than 1 MB"), "{found}");
    fs::write(&file, "{ version: 1, extends: ../0 }")?;
    for number in 0..21 {
        let next = folder.join(number.to_string());
        fs::create_dir(&next)?;
        let text = format!("{{ version: 1, extends: ../{} }}", number + 1);
        fs::write(next.join("design.yaml"), text)?;
    }
    let found = said(folder, DESIGN)?;
    assert!(
        found.ends_with("more than 20 designs extend each other"),
        "{found}"
    );
    Ok(())
}

#[test]
fn mistakes_in_a_manifest_say_what_to_write() -> Result {
    let transforms = [
        ("images: [image/gif]", "only a renderer can have `images`"),
        ("draws: [box]", "only a renderer can have `draws`"),
        ("format: x", "a transform needs `match`, not `format`"),
        (
            "design: { font: body_font }",
            "design.font: not one of `defaults`",
        ),
        (
            "runtime: bun",
            "needs either `command`, or `runtime` and `main`",
        ),
        (
            "downloads: { amiga: { url: 'https://example.com/a' } }",
            "downloads.amiga: unknown; expected one of: any, linux-arm64, linux-x64, macos-arm64, macos-x64, windows-arm64, windows-x64",
        ),
        (
            "downloads: { linux-x64: { url: 'https://example.com/a', sha256: abc } }",
            "downloads.linux-x64.sha256: must be 64 hexadecimal digits",
        ),
    ];
    let config = "{ version: 1, plugins: { own: { path: ./own } } }";
    let file = "own/md-export-plugin.yaml";
    let start = "contract: 1\nname: own\ncommand: [x]\n";
    let transform = format!("{start}kind: transform\nmatch: [{{ type: code, lang: x }}]\n");
    check(file, config, &transform, &transforms)?;
    let renderers = [
        ("format: X.Y", "\"X.Y\" is not lowercase letters and digits"),
        (
            "syntax: [math]\nformat: x",
            "only a transform can have `syntax`",
        ),
        (
            "match: [{ type: code, lang: x }]",
            "a renderer needs `format`, not `match`",
        ),
    ];
    check(
        file,
        config,
        &format!("{start}kind: renderer\n"),
        &renderers,
    )
}

#[test]
fn no_file_of_settings_is_larger_than_1_mb() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let large = "#".repeat(1024 * 1024 + 1);
    let config = "{ version: 1, plugins: { own: { path: own } } }";
    fs::create_dir(folder.join("own"))?;
    fs::write(folder.join("own/md-export-plugin.yaml"), &large)?;
    let found = said(folder, config)?;
    assert!(found.ends_with("larger than 1 MB"), "{found}");
    let found = said(folder, &large)?;
    assert!(found.ends_with("larger than 1 MB"), "{found}");
    let much = format!("{{ version: 1, plugins: [{}] }}", "1,".repeat(300_000));
    let found = said(folder, &much)?;
    assert!(found.ends_with("too much for a config"), "{found}");
    Ok(())
}
