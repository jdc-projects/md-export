//! Hearing of a newer version, from a server on this computer that stands in for GitHub.

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};

use super::*;

pub(crate) const RELEASES: &str = "MD_EXPORT_RELEASES";
pub(crate) const OFF: &str = "MD_EXPORT_NO_UPGRADE_CHECK";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const CONVERT: [&str; 4] = ["convert", "a.md", "-o", "a.html"];
/// Answers as GitHub does below `/github`, never below `/slow`, and badly elsewhere. It notes who asks for what.
const SERVER: &str = r#"
import { appendFileSync } from "node:fs";
const server = Bun.serve({
  port: 0,
  hostname: "localhost",
  tls: { cert: Bun.file("certificate.pem"), key: Bun.file("key.pem") },
  async fetch(request) {
    const { pathname } = new URL(request.url);
    appendFileSync("asked", `${request.method} ${pathname} ${request.headers.get("user-agent")}\n`);
    if (pathname.startsWith("/slow")) await new Promise(() => {});
    if (!pathname.startsWith("/github")) return new Response("<html>");
    return Response.redirect("https://localhost:1/releases/download/v999.0.0/SHA256SUMS");
  },
});
console.log(server.port);
for await (const _ of process.stdin);
process.exit(0);
"#;

/// A user with a page to convert, and releases to hear of.
struct User(TempDir);

impl User {
    fn new() -> Result<Self> {
        let user = Self(folder()?);
        user.release("999.0.0")?;
        Ok(user)
    }

    fn release(&self, version: &str) -> Result {
        let folder = self.0.path().join("latest/download");
        fs::create_dir_all(&folder)?;
        let sums = format!("0  md-export-{version}-schemas.tar.gz\n");
        Ok(fs::write(folder.join("SHA256SUMS"), sums)?)
    }

    fn command(&self, args: &[&str]) -> Result<CommandBuilder> {
        let mut command = CommandBuilder::new(binary()?);
        command.args(args);
        let folder = self.0.path().display().to_string().replace('\\', "/");
        command.env(
            RELEASES,
            format!("file:///{}", folder.trim_start_matches('/')),
        );
        for name in ["XDG_CACHE_HOME", "LOCALAPPDATA"] {
            command.env(name, self.0.path().join("cache"));
        }
        command.env("APPDATA", self.0.path());
        command.env_remove("CI");
        command.env_remove(OFF);
        Ok(command)
    }

    /// What it says after what it made.
    fn hears(&self, command: CommandBuilder) -> Result<Vec<String>> {
        let (status, shown) = start_as(command, self.0.path(), 200)?.end()?;
        assert!(status.success(), "{:?}", shown.now);
        let lines = shown.now.iter();
        let others = lines.skip_while(|line| !line.contains("Converted"));
        Ok(others.skip(1).cloned().collect())
    }

    fn hears_with(&self, name: &str, value: &str) -> Result<Vec<String>> {
        let mut command = self.command(&CONVERT)?;
        command.env(name, value);
        self.hears(command)
    }

    fn cache(&self) -> std::path::PathBuf {
        let folder = if cfg!(windows) {
            "md-export/cache"
        } else {
            "md-export"
        };
        let cache = self.0.path().join("cache").join(folder);
        cache.join("newest-version.json")
    }

    fn write(&self, name: &str, text: &str) -> Result {
        let path = self.0.path().join(name);
        fs::create_dir_all(path.parent().ok_or("a file needs a name")?)?;
        Ok(fs::write(path, text)?)
    }
}

fn news(version: &str) -> Vec<String> {
    vec![format!(
        "md-export {version} is available, and this is {CURRENT}; to upgrade, see https://github.com/jdc-projects/md-export/releases/latest"
    )]
}

#[test]
fn a_newer_version_is_said_and_asked_for_once_a_day() -> Result {
    let user = User::new()?;
    assert_eq!(user.hears(user.command(&CONVERT)?)?, news("999.0.0"));
    // It does not ask again, and so still knows the one from before.
    user.release("999.1.0")?;
    assert_eq!(user.hears(user.command(&CONVERT)?)?, news("999.0.0"));
    for text in [
        r#"{ "asked": 1, "newest": "999.0.0", "since": 1 }"#,
        // As with a clock that was wrong.
        r#"{ "asked": 99999999999, "newest": null, "since": 0 }"#,
        "damaged",
    ] {
        fs::write(user.cache(), text)?;
        let heard = user.hears(user.command(&CONVERT)?)?;
        assert_eq!(heard, news("999.1.0"), "{text}");
    }
    Ok(())
}

#[test]
fn a_version_that_is_not_newer_is_not_said() -> Result {
    for version in [CURRENT, "0.0.1", "not one"] {
        let user = User::new()?;
        user.release(version)?;
        let heard = user.hears(user.command(&CONVERT)?)?;
        assert_eq!(heard, Vec::<String>::new(), "{version}");
        assert!(user.cache().is_file());
    }
    Ok(())
}

#[test]
fn some_hear_nothing_and_do_not_ask() -> Result {
    let check = |user: &User, heard: Vec<String>, what: &str| {
        assert_eq!(heard, Vec::<String>::new(), "{what}");
        assert!(!user.cache().exists(), "{what}");
    };
    let user = User::new()?;
    for name in [OFF, "CI"] {
        check(&user, user.hears_with(name, "1")?, name);
    }
    for more in [&["--quiet"][..], &["--log-format", "json"]] {
        let command = user.command(&[&CONVERT[..], more].concat())?;
        check(&user, user.hears(command)?, more[0]);
    }
    // A file that never ends must not be waited for.
    #[cfg(unix)]
    {
        fs::create_dir_all(user.cache().parent().ok_or("no folder")?)?;
        std::os::unix::fs::symlink("/dev/zero", user.cache())?;
        assert_eq!(user.hears(user.command(&CONVERT)?)?, Vec::<String>::new());
        fs::remove_file(user.cache())?;
    }
    // What is not converted is no reason to ask.
    user.write(
        "none.yaml",
        "{ version: 1, jobs: { a: { files: ['none/*.md'], format: html, output: a.html } } }",
    )?;
    for args in [&["convert", "none.md"][..], &["--config", "none.yaml"]] {
        let (status, _) = start_as(user.command(args)?, user.0.path(), 200)?.end()?;
        assert!(!status.success());
        assert!(!user.cache().exists());
    }
    // The user's own config counts beside that of a project, which can only turn it off too.
    let off = "{ version: 1, upgrade_check: false }";
    let on = "{ version: 1, upgrade_check: true }";
    for (own, project) in [
        (off, on),
        (on, off),
        ("not: right: at all", on),
        ("{ version: 1, upgrade_check: no }", on),
    ] {
        user.write("md-export/md-export.yaml", own)?;
        user.write("md-export.yaml", project)?;
        let what = format!("{own} {project}");
        let output = Command::new(binary()?)
            .args(["config", "check"])
            .current_dir(user.0.path())
            .env("XDG_CONFIG_HOME", user.0.path())
            .env("APPDATA", user.0.path())
            .output()?;
        let said = String::from_utf8(output.stdout)?;
        let is_off = said.contains("# `upgrade_check` is off, as your own config");
        assert_eq!(is_off, project == on, "{said}");
        check(&user, user.hears(user.command(&CONVERT)?)?, &what);
    }
    Ok(())
}

#[test]
fn a_script_hears_nothing() -> Result {
    let user = User::new()?;
    // Only what it makes goes elsewhere.
    #[cfg(unix)]
    {
        let mut command = user.command(&[])?;
        let line = format!("\"$0\" {} | cat", CONVERT.join(" "));
        let start = ["sh", "-c", &line].map(OsString::from);
        command.get_argv_mut().splice(0..0, start);
        assert_eq!(user.hears(command)?, Vec::<String>::new());
        assert!(!user.cache().exists());
    }
    let output = Command::new(binary()?)
        .args(CONVERT)
        .current_dir(user.0.path())
        .env(RELEASES, "file:///none")
        .env("HOME", user.0.path())
        .env("XDG_CONFIG_HOME", user.0.path())
        .env("APPDATA", user.0.path())
        .env("XDG_CACHE_HOME", user.0.path().join("cache"))
        .env("LOCALAPPDATA", user.0.path().join("cache"))
        .env_remove("CI")
        .env_remove(OFF)
        .env_remove("MD_EXPORT_CONFIG")
        .output()?;
    assert!(output.status.success());
    assert_eq!(output.stderr, b"");
    assert!(!user.cache().exists());
    Ok(())
}

#[test]
fn a_server_is_asked_once_and_never_waited_for() -> Result {
    let user = User::new()?;
    let made = rcgen::generate_simple_self_signed(["localhost".into()])?;
    user.write("certificate.pem", &made.cert.pem())?;
    user.write("key.pem", &made.signing_key.serialize_pem())?;
    user.write("server.ts", SERVER)?;
    let program = if cfg!(windows) { "bun.exe" } else { "bun" };
    let bun = Path::new(&binary()?)
        .with_file_name("runtimes")
        .join(program);
    let mut server = Command::new(bun)
        .arg("server.ts")
        .current_dir(user.0.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut port = String::new();
    BufReader::new(server.stdout.take().ok_or("no stdout")?).read_line(&mut port)?;
    for (place, expected) in [
        ("slow", vec![]),
        ("wrong", vec![]),
        ("github", news("999.0.0")),
    ] {
        let hears = || {
            let mut command = user.command(&CONVERT)?;
            let releases = format!("https://localhost:{}/{place}", port.trim());
            command.env(RELEASES, releases);
            command.env("NO_PROXY", "localhost");
            let certificate = user.0.path().join("certificate.pem");
            command.env("MD_EXPORT_CERTIFICATES", certificate);
            user.hears(command)
        };
        // On a busy computer, the answer can take longer than md-export waits.
        for _ in 0..20 {
            let _ = fs::remove_file(user.cache());
            let _ = fs::remove_file(user.0.path().join("asked"));
            if hears()? == expected && user.0.path().join("asked").exists() {
                break;
            }
        }
        assert_eq!(hears()?, expected, "{place}");
        let asked = fs::read_to_string(user.0.path().join("asked"))?;
        let request = format!("GET /{place}/latest/download/SHA256SUMS md-export/{CURRENT}\n");
        assert_eq!(asked, request);
    }
    drop(server.stdin.take());
    server.wait()?;
    Ok(())
}

/// They have a version some time after its release.
#[cfg(unix)]
#[test]
fn a_package_manager_gets_time() -> Result {
    let user = User::new()?;
    let program = Path::new(&binary()?).canonicalize()?;
    let installed = user.0.path().join("installed");
    fs::create_dir(&installed)?;
    for entry in fs::read_dir(program.parent().ok_or("a program needs a folder")?)? {
        let entry = entry?;
        let to = installed.join(entry.file_name());
        if entry.path() == program {
            md_export_tests::place_program(&program, &to)?;
        } else {
            std::os::unix::fs::symlink(entry.path(), to)?;
        }
    }
    fs::write(installed.join("installed-by-package"), "apt\n")?;
    let hears = || {
        let mut command = user.command(&CONVERT)?;
        command.get_argv_mut()[0] = installed.join("md-export").into();
        user.hears(command)
    };
    assert_eq!(hears()?, Vec::<String>::new());
    let known = fs::read_to_string(user.cache())?;
    let (start, _) = known.split_once("\"since\"").ok_or("no time")?;
    let expected = format!(
        "md-export 999.0.0 is available, and this is {CURRENT}; to upgrade, run `sudo apt update`, then `sudo apt install md-export`"
    );
    // The second is as with a clock that was wrong.
    for since in [1, 99_999_999_999_u64] {
        fs::write(user.cache(), format!("{start}\"since\":{since}}}"))?;
        assert_eq!(hears()?, [&*expected], "{since}");
    }
    Ok(())
}

/// Also if the first try was too early to ask.
#[test]
fn who_waits_for_changes_hears_of_it() -> Result {
    let user = User::new()?;
    let command = user.command(&["convert", "late.md", "-o", "late.html", "--watch"])?;
    let waiting = start_as(command, user.0.path(), 200)?;
    waiting.wait_for(|line| line.starts_with("Waiting"))?;
    user.write("late.md", "# Late\n")?;
    waiting.wait_for(|line| line.contains("999.0.0 is available"))?;
    waiting.interrupt_at("md-export 999.0.0")?.end()?;
    Ok(())
}
