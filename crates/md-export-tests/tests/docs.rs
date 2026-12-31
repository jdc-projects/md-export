//! `md-export docs`, with programs that stand in for a browser.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use md_export_tests::described;
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

/// A folder whose path has a space, with a browser in it that writes down what it was asked to open.
fn with_browser(name: &str) -> Result<(TempDir, PathBuf)> {
    let folder = tempfile::Builder::new().prefix("a b").tempdir()?;
    let browser = folder.path().join(name);
    let script = if cfg!(windows) {
        "@echo %~1> \"%~dp0opened\"\r\n"
    } else {
        "#!/bin/sh\necho \"$1\" > \"${0%/*}/opened\"\n"
    };
    fs::write(&browser, script)?;
    #[cfg(unix)]
    fs::set_permissions(
        &browser,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )?;
    Ok((folder, browser))
}

fn command(args: &[&str]) -> Result<Command> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let mut command = Command::new(program);
    command
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    Ok(command)
}

/// What the command says, which must be the docs of this very program, then what it warns of.
fn page_and_warning(command: &mut Command) -> Result<(String, String)> {
    let output = command.output()?;
    assert!(output.status.success(), "{}", described(&output));
    let page = String::from_utf8(output.stdout)?.trim_end().to_owned();
    let expected = Path::new(&env::var("MD_EXPORT_BIN")?)
        .with_file_name("docs.html")
        .canonicalize()?;
    assert_eq!(Path::new(&page).canonicalize()?, expected);
    assert!(fs::read_to_string(&page)?.contains("md-export docs"));
    Ok((page, String::from_utf8(output.stderr)?))
}

#[test]
fn the_browser_gets_the_page() -> Result {
    let (folder, browser) = with_browser(if cfg!(windows) {
        "browser.cmd"
    } else {
        "browser"
    })?;
    let (page, warning) = page_and_warning(command(&["docs"])?.env("BROWSER", browser))?;
    assert_eq!(warning, "");
    assert_eq!(
        fs::read_to_string(folder.path().join("opened"))?.trim_end(),
        page
    );
    Ok(())
}

#[test]
fn only_the_path_opens_nothing() -> Result {
    let (folder, browser) = with_browser(if cfg!(windows) {
        "browser.cmd"
    } else {
        "browser"
    })?;
    let (_, warning) = page_and_warning(command(&["docs", "--path"])?.env("BROWSER", browser))?;
    assert_eq!(warning, "");
    assert!(!folder.path().join("opened").exists());
    Ok(())
}

#[test]
fn a_program_in_the_current_directory_is_never_started() -> Result {
    let (here, _) = with_browser("browser.cmd")?;
    let (folder, _) = with_browser("browser.cmd")?;
    let paths = [Path::new("."), Path::new(""), folder.path()];
    let mut command = command(&["docs"])?;
    command
        .current_dir(here.path())
        .env("PATH", env::join_paths(paths)?)
        .env("BROWSER", "browser.cmd");
    let (_, warning) = page_and_warning(&mut command)?;
    assert_eq!(warning, "");
    assert!(folder.path().join("opened").exists());
    assert!(!here.path().join("opened").exists());
    Ok(())
}

/// Elsewhere this would open the real browser.
#[cfg(target_os = "linux")]
#[test]
fn the_systems_own_command_is_next() -> Result {
    let (folder, _) = with_browser("xdg-open")?;
    let mut command = command(&["docs"])?;
    let path = format!("{}:{}", folder.path().display(), env::var("PATH")?);
    command.env("PATH", path);
    for browser in ["/there/is/none", "/bin/false"] {
        let (_, warning) = page_and_warning(command.env("BROWSER", browser))?;
        assert_eq!(
            warning,
            "  WARN cannot open a browser; the docs are in this file:\n"
        );
    }
    assert!(!folder.path().join("opened").exists(), "there is no screen");
    let (page, warning) = page_and_warning(command.env("DISPLAY", ":0"))?;
    assert_eq!(warning, "");
    assert_eq!(
        fs::read_to_string(folder.path().join("opened"))?.trim_end(),
        page
    );
    Ok(())
}
