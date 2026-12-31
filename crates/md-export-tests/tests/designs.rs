//! `md-export designs`, as somebody makes a design, looks at it and uses it.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use md_export_tests::described;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// Runs md-export in `folder`, where the user's own settings are in `settings`.
fn run(folder: &Path, args: &[&str]) -> Result<Output> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let settings = folder.join("settings");
    Ok(Command::new(program)
        .args(args)
        .current_dir(folder)
        .env("XDG_CONFIG_HOME", &settings)
        .env("APPDATA", &settings)
        .env("SOURCE_DATE_EPOCH", "0") // so that outputs can be compared
        .env_remove("MD_EXPORT_CONFIG")
        .output()?)
}

fn succeed(folder: &Path, args: &[&str]) -> Result<String> {
    let output = run(folder, args)?;
    assert!(output.status.success(), "{args:?}: {}", described(&output));
    Ok(String::from_utf8(output.stdout)?)
}

/// Turns each setting that is a comment into one that applies, or only those that have the value of the design it extends.
fn with_settings(text: &str, has_examples: bool) -> String {
    let mut is_example = false;
    let lines = text.lines().map(|line| {
        is_example = !line.is_empty() && (is_example || line.ends_with("For example:"));
        match line.strip_prefix('#') {
            Some(setting) if line.starts_with("#  ") || !setting.starts_with(' ') => {
                if is_example && !has_examples {
                    line
                } else {
                    setting
                }
            }
            _ => line,
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// What it says of the design it starts from is so: it looks the same with all of that set.
#[test]
fn a_new_design_looks_like_the_one_it_extends() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let page = include_str!("../cases/designs/everything.md");
    fs::write(folder.join("page.md"), page)?;
    for base in [
        "plain",
        "modern",
        "bold",
        "formal",
        "compact",
        "swiss",
        "datasheet",
    ] {
        let look = |design: &str| -> Result<Vec<Vec<u8>>> {
            let formats = ["html", "docx"].into_iter().map(|format| {
                let output = format!("page.{format}");
                let args = ["convert", "page.md", "-o", &output, "--design", design];
                succeed(folder, &args)?;
                Ok(fs::read(folder.join(output))?)
            });
            formats.collect()
        };
        let place = format!("./of/{base}");
        succeed(folder, &["designs", "new", &place, "--from", base])?;
        let file = folder.join(&place).join("design.yaml");
        let text = fs::read_to_string(&file)?;
        let expected = look(base)?;
        assert!(look(&place)? == expected, "{base}: as it was made");
        let own = with_settings(&text, false);
        assert!(own.contains("\nheadings:") && own != text, "{own}");
        fs::write(&file, own)?;
        assert!(look(&place)? == expected, "{base}: with its own settings");
        let all = with_settings(&text, true);
        assert!(all.contains("\nlogo:") && !all.contains("\n#logo"), "{all}");
        fs::write(
            &file,
            all.replace("logo: { file: logo.svg", "logo: { file: ../logo.svg"),
        )?;
        let checked = run(folder, &["designs", "check", &place])?;
        // All but that the logo is not there.
        assert!(
            described(&checked).contains("logo"),
            "{}",
            described(&checked)
        );
    }
    Ok(())
}

#[test]
fn a_design_and_the_one_it_extends_can_move_together() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let logo = r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><path d="M0 0h9v9z"/></svg>"#;
    succeed(
        folder,
        &["designs", "new", "./project/base", "--from", "bold"],
    )?;
    let base = folder.join("project/base");
    fs::write(base.join("logo.svg"), logo)?;
    let file = base.join("design.yaml");
    let text = fs::read_to_string(&file)?;
    fs::write(&file, text + "\nlogo: logo.svg\n")?;
    let args = [
        "designs",
        "new",
        "./project/looks/child",
        "--from",
        "./project/base",
    ];
    succeed(folder, &args)?;
    fs::rename(folder.join("project"), folder.join("moved"))?;
    succeed(folder, &["designs", "check", "./moved/looks/child"])?;
    let child = fs::read_to_string(folder.join("moved/looks/child/design.yaml"))?;
    assert!(child.contains("extends: \"../../base\"\n"), "{child}");
    assert!(child.contains("has one, which this has too"), "{child}");

    // One for every project stays where it is.
    let base = "./moved/base";
    succeed(folder, &["designs", "new", "own", "--from", base])?;
    let only_here = "It extends own, which is only on this computer";
    let said = succeed(folder, &["designs", "new", "./of-own", "--from", "own"])?;
    assert!(said.contains(only_here), "{said}");
    let said = succeed(folder, &["designs", "new", "./of-path", "--from", base])?;
    assert!(!said.contains("only on this computer"), "{said}");
    let said = succeed(folder, &["designs", "new", "./of-ours", "--from", "bold"])?;
    assert!(!said.contains("only on this computer"), "{said}");
    let own = fs::read_to_string(folder.join("settings/md-export/designs/own/design.yaml"))?;
    let extends = own.lines().find(|line| line.starts_with("extends: "));
    assert!(!extends.ok_or("extends nothing")?.contains(".."), "{own}");
    Ok(())
}

#[test]
fn a_new_design_has_a_name_that_a_config_can_use() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    for name in [
        "", " ", "true", "No", "12", "a b", "~", "*a", "CON", "com1", "a:b", "Modern",
    ] {
        let made = run(folder, &["designs", "new", name])?;
        assert_eq!(
            made.status.code(),
            Some(2),
            "{name:?}: {}",
            described(&made)
        );
    }
    assert!(!folder.join("settings").exists());
    for name in ["Größe", "acme-2026", "名前", "comx", "com10"] {
        succeed(folder, &["designs", "new", name])?;
        succeed(folder, &["designs", "check", name])?;
    }
    let failed = run(folder, &["designs", "new", "./left", "--from", "nope"])?;
    assert_eq!(failed.status.code(), Some(2));
    assert!(!folder.join("left").exists(), "a failure leaves nothing");
    Ok(())
}

#[test]
fn a_design_works_by_name_in_every_project() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let made = succeed(folder, &["designs", "new", "acme", "--from", "modern"])?;
    let place = folder.join("settings/md-export/designs/acme");
    let file = place.join("design.yaml");
    // With the separators of this computer alone.
    let shown: PathBuf = file.components().collect();
    assert!(made.contains(&shown.display().to_string()), "{made}");
    let text = fs::read_to_string(&file)?;
    fs::write(&file, text + "\nprimary: \"#0f4c5c\"\n")?;

    let again = run(folder, &["designs", "new", "acme"])?;
    assert_eq!(again.status.code(), Some(2));
    assert!(described(&again).contains("is already there"));
    assert!(fs::read_to_string(&file)?.contains("#0f4c5c"));

    let listed = succeed(folder, &["designs", "list"])?;
    let (ours, own) = listed
        .split_once("Your own designs")
        .ok_or("none of one's own")?;
    assert!(
        ours.contains("  modern\n") && own.contains("  acme\n"),
        "{listed}"
    );

    fs::write(folder.join("page.md"), "# Title\n")?;
    for project in ["one", "two"] {
        let config = folder.join(format!("{project}.yaml"));
        fs::write(&config, "{ version: 1, design: acme }")?;
        let config = config.to_str().ok_or("not text")?;
        let page = format!("{project}.html");
        succeed(
            folder,
            &["convert", "page.md", "-o", &page, "--config", config],
        )?;
        assert!(fs::read_to_string(folder.join(page))?.contains("#0f4c5c"));
        let checked = succeed(folder, &["config", "check", "--config", config])?;
        assert!(checked.contains("# Design: in "), "{checked}");
    }
    Ok(())
}

#[test]
fn a_preview_has_the_changes_asked_for() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let preview = ["designs", "preview", "modern", "--format", "html"];
    succeed(
        folder,
        &[&preview[..], &["--set", "primary=#aa0044"]].concat(),
    )?;
    let page = fs::read_to_string(folder.join("modern-preview.html"))?;
    assert!(page.contains("#aa0044") && page.contains("<svg") | page.contains("image/svg"));
    for (change, message) in [
        ("nope=1", "--set nope: not something to change in modern"),
        ("primary=", "--set primary=: must be like primary=#0f4c5c"),
        (
            "extends=bold",
            "--set extends=bold: is not something to change",
        ),
        ("charts=[#aa0044, #00ff00]", "put each colour in quotes"),
    ] {
        let wrong = run(folder, &[&preview[..], &["--set", change]].concat())?;
        assert_eq!(wrong.status.code(), Some(2), "{change}");
        assert!(described(&wrong).contains(message), "{}", described(&wrong));
    }
    let own = "{ version: 1, plugins: { nope: { enabled: true } } }";
    fs::write(folder.join("md-export.yaml"), own)?; // of which it only takes the fonts
    let output = run(folder, &["designs", "preview", "bold", "-o", "-"])?;
    assert!(output.stdout.starts_with(b"%PDF-") && output.stdout.ends_with(b"%%EOF"));
    Ok(())
}
