//! `md-export designs`, as somebody makes a design, looks at it and uses it.

use std::{
    env,
    error::Error,
    fs,
    path::Path,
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
        .env_remove("MD_EXPORT_CONFIG")
        .output()?)
}

fn succeed(folder: &Path, args: &[&str]) -> Result<String> {
    let output = run(folder, args)?;
    assert!(output.status.success(), "{args:?}: {}", described(&output));
    Ok(String::from_utf8(output.stdout)?)
}

/// Turns each setting that is a comment into one that applies.
fn with_all(text: &str) -> String {
    let lines = text.lines().map(|line| match line.strip_prefix('#') {
        Some(setting) if line.starts_with("#  ") || !setting.starts_with(' ') => setting,
        _ => line,
    });
    lines.collect::<Vec<_>>().join("\n")
}

#[test]
fn a_new_design_is_right_as_it_is_and_with_all_that_it_suggests() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    for base in [
        "plain",
        "modern",
        "bold",
        "formal",
        "compact",
        "swiss",
        "datasheet",
    ] {
        let place = format!("./of/{base}");
        succeed(folder, &["designs", "new", &place, "--from", base])?;
        succeed(folder, &["designs", "check", &place])?;
        let file = folder.join(&place).join("design.yaml");
        let text = fs::read_to_string(&file)?;
        let all = with_all(&text);
        assert!(
            all.contains("\nprimary: ") && all.contains("\nheadings:"),
            "{all}"
        );
        fs::write(&file, all)?;
        succeed(folder, &["designs", "check", &place])?;
    }
    Ok(())
}

#[test]
fn a_design_works_by_name_in_every_project() -> Result {
    let folder = tempfile::tempdir()?;
    let folder = folder.path();
    let made = succeed(folder, &["designs", "new", "acme", "--from", "modern"])?;
    let place = folder.join("settings/md-export/designs/acme");
    let file = place.join("design.yaml");
    assert!(made.contains(&file.display().to_string()), "{made}");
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
    let page = fs::read_to_string(folder.join("modern.html"))?;
    assert!(page.contains("#aa0044") && page.contains("<svg") | page.contains("image/svg"));
    let wrong = run(folder, &[&preview[..], &["--set", "nope=1"]].concat())?;
    assert_eq!(wrong.status.code(), Some(2));
    assert!(described(&wrong).contains("--set nope: not something to change in modern"));
    Ok(())
}
