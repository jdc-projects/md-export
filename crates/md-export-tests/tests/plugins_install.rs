//! Plugins from Git repositories, and fonts, on a server of this computer's own.

mod fonts;
mod git_designs;

use std::{
    env,
    error::Error,
    fs,
    io::{BufRead, BufReader, Cursor, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
};

use flate2::{Compression, write::GzEncoder};
use md_export_tests::{checksum, described};
use tempfile::TempDir;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const DOCUMENT: &str = "```shout\nhello\n```\n";
const INSTALL: [&str; 3] = ["plugins", "install", "--yes"];
const UPDATE: [&str; 3] = ["plugins", "update", "--yes"];
const MISSING: &str = "not installed; run `md-export install`";

/// A project, a user's folders, and a server with `someone/shout` on it.
struct Computer {
    home: TempDir,
    server: Child,
    address: String,
}

impl Drop for Computer {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

fn binary() -> Result<PathBuf> {
    let binary = env::var_os("MD_EXPORT_BIN");
    Ok(binary
        .ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?
        .into())
}

/// A renderer that writes this word and what it is given, so that a test can see which version ran.
fn plugin(word: &str) -> String {
    format!(
        "const {{ document }} = await Bun.stdin.json();
const text = {word:?} + \" \" + document.children[0]?.value;
const output = Buffer.from(text).toString(\"base64\");
await Bun.write(Bun.stdout, JSON.stringify({{ contract: 1, output }}));
"
    )
}

const MANIFEST: &str = "contract: 1
name: shout
kind: renderer
format: shout
runtime: bun
main: plugin.js
";

impl Computer {
    fn new() -> Result<Self> {
        let home = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))?;
        for folder in ["project", "config", "data", "server/someone"] {
            fs::create_dir_all(home.path().join(folder))?;
        }
        let made = rcgen::generate_simple_self_signed(["localhost".into()])?;
        let [certificate, key] = ["certificate.pem", "key.pem"].map(|name| home.path().join(name));
        fs::write(&certificate, made.cert.pem())?;
        fs::write(&key, made.signing_key.serialize_pem())?;

        let bun = binary()?.with_file_name("runtimes").join(if cfg!(windows) {
            "bun.exe"
        } else {
            "bun"
        });
        let mut server = Command::new(bun)
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/git/server.ts"))
            .args([&home.path().join("server"), &certificate, &key])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut port = String::new();
        let stdout = server.stdout.take().ok_or("no stdout")?;
        BufReader::new(stdout).read_line(&mut port)?;
        let computer = Self {
            home,
            server,
            address: format!("https://localhost:{}", port.trim()),
        };
        fs::write(computer.project().join("page.md"), DOCUMENT)?;
        computer.make_repository("shout")?;
        computer.commit(
            "shout",
            &[
                ("md-export-plugin.yaml", MANIFEST),
                ("plugin.js", &plugin("one")),
            ],
        )?;
        Ok(computer)
    }

    /// With everything of `someone` trusted.
    fn trusting() -> Result<Self> {
        let computer = Self::new()?;
        let owner = format!("{}/someone", computer.address);
        computer.succeeds(&["trust", "add", &owner])?;
        Ok(computer)
    }

    /// The plugin of the first says `one`, and that of the second `two`.
    fn with_two_commits() -> Result<(Self, String, String)> {
        let computer = Self::trusting()?;
        let first = computer.git("shout", &["rev-parse", "HEAD"])?;
        let second = computer.commit("shout", &[("plugin.js", &plugin("two"))])?;
        Ok((computer, first, second))
    }

    fn project(&self) -> PathBuf {
        self.home.path().join("project")
    }

    fn server(&self) -> PathBuf {
        self.home.path().join("server")
    }

    fn store(&self) -> PathBuf {
        let data = self.home.path().join("data");
        if cfg!(windows) {
            data.join("md-export").join("plugins")
        } else {
            data.join("md-export-plugins")
        }
    }

    /// Runs the real Git, which only these tests need.
    fn git(&self, repository: &str, args: &[&str]) -> Result<String> {
        let nothing = self.home.path().join("nothing");
        let output = Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@localhost"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(self.server().join("someone").join(repository))
            .env("GIT_CONFIG_GLOBAL", &nothing)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()?;
        if !output.status.success() {
            return Err(format!("git {args:?}: {}", described(&output)).into());
        }
        Ok(String::from_utf8(output.stdout)?.trim().into())
    }

    fn make_repository(&self, name: &str) -> Result {
        fs::create_dir_all(self.server().join("someone").join(name))?;
        self.git(name, &["init", "--quiet", "--initial-branch=main"])?;
        // As GitHub does.
        self.git(name, &["config", "uploadpack.allowAnySHA1InWant", "true"])?;
        Ok(())
    }

    fn commit(&self, repository: &str, files: &[(&str, &str)]) -> Result<String> {
        for (name, text) in files {
            let path = self.server().join("someone").join(repository).join(name);
            fs::create_dir_all(path.parent().ok_or("a file needs a name")?)?;
            fs::write(path, text)?;
        }
        self.git(repository, &["add", "."])?;
        self.git(repository, &["commit", "--quiet", "--message=Change"])?;
        self.git(repository, &["rev-parse", "HEAD"])
    }

    /// A config with the plugin from there.
    fn config(&self, repository: &str, reference: &str) -> Result {
        self.config_with(repository, reference, "")
    }

    fn config_with(&self, repository: &str, reference: &str, more: &str) -> Result {
        let address = &self.address;
        let text = format!(
            "version: 1
plugins:
  shout:
    git: {address}/{repository}
    ref: {reference}
{more}"
        );
        Ok(fs::write(self.project().join("md-export.yaml"), text)?)
    }

    fn command(&self, args: &[&str]) -> Result<Command> {
        let mut command = Command::new(binary()?);
        command
            .args(args)
            .current_dir(self.project())
            .stdin(Stdio::null())
            // None of Git, curl and the rest.
            .env("PATH", self.home.path().join("nothing"))
            .env("HOME", self.home.path())
            .env("XDG_CONFIG_HOME", self.home.path().join("config"))
            .env("APPDATA", self.home.path().join("config"))
            .env("XDG_DATA_HOME", self.home.path().join("data"))
            .env("LOCALAPPDATA", self.home.path().join("data"))
            .env(
                "MD_EXPORT_CERTIFICATES",
                self.home.path().join("certificate.pem"),
            )
            .env("MD_EXPORT_GOOGLE_FONTS", &self.address)
            .env("NO_PROXY", "localhost");
        Ok(command)
    }

    fn succeeds(&self, args: &[&str]) -> Result<String> {
        let output = self.command(args)?.output()?;
        if !output.status.success() {
            return Err(format!("{args:?}: {}", described(&output)).into());
        }
        Ok(String::from_utf8(output.stdout)?)
    }

    fn fails(&self, args: &[&str], message: &str) -> Result {
        fails(&mut self.command(args)?, message)
    }

    /// Converts the page, and gives what the plugin wrote.
    fn converts(&self) -> Result<String> {
        self.succeeds(&["convert", "page.md", "--output", "-", "--format", "shout"])
    }

    fn lock(&self) -> Result<String> {
        Ok(fs::read_to_string(self.project().join("md-export.lock"))?)
    }

    fn publish(&self, path: &str, data: &[u8]) -> Result<String> {
        let to = self.server().join(path);
        fs::create_dir_all(to.parent().ok_or("a file needs a name")?)?;
        fs::write(to, data)?;
        Ok(format!("{}/{path}", self.address))
    }

    fn token_variable(&self) -> Result<String> {
        let port = self.address.rsplit(':').next().ok_or("no port")?;
        Ok(format!("MD_EXPORT_TOKEN_localhost_{port}"))
    }

    fn trust(&self, places: &[&str]) -> Result {
        for place in places {
            self.succeeds(&["trust", "add", &format!("{}/{place}", self.address)])?;
        }
        Ok(())
    }

    /// A repository whose program is only in a download.
    fn needs_download(&self, downloads: &str) -> Result {
        self.make_repository("built")?;
        let manifest = format!("{MANIFEST}downloads:\n{downloads}");
        self.commit("built", &[("md-export-plugin.yaml", &manifest)])?;
        self.config("someone/built", "main")
    }
}

fn fails(command: &mut Command, message: &str) -> Result {
    let output = command.output()?;
    if output.status.success() || !String::from_utf8_lossy(&output.stderr).contains(message) {
        return Err(format!("not {message:?}: {}", described(&output)).into());
    }
    Ok(())
}

fn zipped(files: &[(&str, &str)]) -> Result<Vec<u8>> {
    let mut archive = ZipWriter::new(Cursor::new(vec![]));
    for (name, text) in files {
        archive.start_file(*name, SimpleFileOptions::default())?;
        archive.write_all(text.as_bytes())?;
    }
    Ok(archive.finish()?.into_inner())
}

fn tarred(files: &[(&str, &str)]) -> Result<Vec<u8>> {
    let mut archive = tar::Builder::new(GzEncoder::new(vec![], Compression::fast()));
    for (name, text) in files {
        let mut header = tar::Header::new_gnu();
        // Not `set_path`, which refuses the names that a test needs.
        header.as_gnu_mut().ok_or("not GNU")?.name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        archive.append(&header, text.as_bytes())?;
    }
    Ok(archive.into_inner()?.finish()?)
}

fn platform() -> String {
    let processor = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    format!("{}-{processor}", env::consts::OS)
}

#[test]
fn a_tag_branch_or_commit_works() -> Result {
    let computer = Computer::trusting()?;
    computer.git("shout", &["tag", "v1"])?;
    computer.git("shout", &["tag", "--annotate", "--message=Two", "v2"])?;
    let first = computer.git("shout", &["rev-parse", "HEAD"])?;
    computer.commit("shout", &[("plugin.js", &plugin("two"))])?;
    for (reference, word) in [
        ("v1", "one"),
        ("v2", "one"),
        ("refs/tags/v2", "one"),
        (&first, "one"),
        (&first.to_uppercase(), "one"),
        ("main", "two"),
    ] {
        computer.config("someone/shout.git", reference)?;
        computer.fails(&["convert", "page.md"], MISSING)?;
        let said = computer.succeeds(&INSTALL)?;
        assert!(said.contains("Installed shout\n"), "{said}");
        assert_eq!(computer.converts()?, format!("{word} hello"), "{reference}");
        assert_eq!(computer.succeeds(&INSTALL)?, "Every plugin is installed\n");
    }
    computer.succeeds(&["plugins", "check"])?;
    let shown = computer.succeeds(&["config", "check"])?;
    assert!(shown.contains("ref: \"main\""), "{shown}");
    Ok(())
}

#[test]
fn a_branch_moves_only_with_update() -> Result {
    let computer = Computer::trusting()?;
    computer.config("someone/shout", "main")?;
    computer.succeeds(&INSTALL)?;
    let lock = computer.lock()?;
    let second = computer.commit("shout", &[("plugin.js", &plugin("two"))])?;
    assert_eq!(computer.succeeds(&INSTALL)?, "Every plugin is installed\n");
    assert_eq!(computer.converts()?, "one hello");

    // As on another computer, with the same lock file.
    fs::remove_dir_all(computer.store())?;
    computer.fails(&["convert", "page.md"], MISSING)?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "one hello");
    assert_eq!(computer.lock()?, lock);

    let said = computer.succeeds(&UPDATE)?;
    assert!(said.contains(&second), "{said}");
    assert_eq!(computer.converts()?, "two hello");
    assert!(computer.lock()?.contains(&second));
    Ok(())
}

#[test]
fn install_and_update_do_all_that_the_config_uses() -> Result {
    let (computer, first, second) = Computer::with_two_commits()?;
    let nothing = "The config takes no plugins or designs from Git repositories, and names no fonts from Google Fonts\n";
    assert_eq!(computer.succeeds(&["install"])?, nothing);
    computer.config("someone/shout", "main")?;
    computer.fails(&["install"], "use --yes")?;
    computer.fails(&["update"], "use --yes")?;
    assert!(computer.lock().is_err());
    computer.succeeds(&["install", "--yes"])?;
    assert_eq!(computer.converts()?, "two hello");

    let old = computer.lock()?.replace(&second, &first);
    fs::write(computer.project().join("md-export.lock"), old)?;
    computer.succeeds(&["install", "--yes"])?;
    assert_eq!(computer.converts()?, "one hello");
    let said = computer.succeeds(&["update", "--yes"])?;
    assert!(
        said.contains("For md-export itself, run `md-export upgrade`\n"),
        "{said}"
    );
    assert_eq!(computer.converts()?, "two hello");

    // What an older md-export asks of a newer one is not about the config.
    let lock = computer.lock()?;
    computer.commit("shout", &[("plugin.js", &plugin("three"))])?;
    computer.fails(
        &["update", "--finish"],
        "only for `md-export upgrade` itself",
    )?;
    assert_eq!(computer.lock()?, lock);
    Ok(())
}

#[test]
fn nothing_happens_without_a_yes() -> Result {
    let computer = Computer::trusting()?;
    computer.config("someone/shout", "main")?;
    computer.fails(&INSTALL[..2], "use --yes")?;
    for (answer, is_installed) in [("n\n", false), ("\n", false), ("Y\n", true)] {
        let mut command = computer.command(&INSTALL[..2])?;
        let mut running = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = running.stdin.take().ok_or("no stdin")?;
        stdin.write_all(answer.as_bytes())?;
        drop(stdin);
        let output = running.wait_with_output()?;
        assert_eq!(output.status.success(), is_installed, "{answer:?}");
        assert_eq!(computer.lock().is_ok(), is_installed);
        assert_eq!(computer.store().exists(), is_installed);
    }
    Ok(())
}

#[test]
fn only_a_trusted_owner_is_asked() -> Result {
    let computer = Computer::new()?;
    computer.config("someone/shout", "main")?;
    let owner = format!(
        "{}/someone",
        computer.address.trim_start_matches("https://")
    );
    let untrusted = format!("run `md-export trust add {owner}`");
    computer.fails(&INSTALL, &untrusted)?;
    computer.fails(&["convert", "page.md"], &untrusted)?;
    computer.succeeds(&["trust", "add", &owner])?;
    computer.succeeds(&INSTALL)?;
    computer.converts()?;
    // Nor does one that is installed run once its owner is not trusted.
    computer.succeeds(&["trust", "remove", &owner])?;
    computer.fails(&["convert", "page.md"], &untrusted)?;

    let list = computer.succeeds(&["trust", "list"])?;
    assert_eq!(list, "github.com/jdc-projects\n");
    computer.succeeds(&["trust", "remove", "github.com/jdc-projects"])?;
    assert_eq!(computer.succeeds(&["trust", "list"])?, "");
    Ok(())
}

#[test]
fn a_commit_must_be_on_a_branch_or_tag() -> Result {
    let computer = Computer::trusting()?;
    // As one that is only in a fork is, on GitHub.
    let tree = computer.git("shout", &["rev-parse", "HEAD^{tree}"])?;
    let loose = computer.git("shout", &["commit-tree", &tree, "-m", "Loose"])?;
    computer.git("shout", &["update-ref", "refs/pull/1/head", &loose])?;
    computer.config("someone/shout", &loose)?;
    computer.fails(&INSTALL, "on a branch or tag")?;
    for (reference, message) in [
        ("refs/pull/1/head", "no tag or branch"),
        // In quotes, as it may look like a number.
        (
            &format!("'{}'", &loose[..12]),
            "a commit needs all 40 digits",
        ),
        ("missing", "no tag or branch"),
        ("'*'", "cannot be a tag or branch"),
        ("'a:b'", "cannot be a tag or branch"),
    ] {
        computer.config("someone/shout", reference)?;
        computer.fails(&INSTALL, message)?;
    }
    // Two of the same name, for different commits.
    computer.git("shout", &["tag", "same"])?;
    computer.commit("shout", &[("plugin.js", &plugin("two"))])?;
    computer.git("shout", &["branch", "same"])?;
    computer.config("someone/shout", "same")?;
    computer.fails(&INSTALL, "both a tag and a branch")?;
    computer.config("someone/shout", "refs/heads/same")?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "two hello");
    Ok(())
}

#[test]
fn a_private_repository_needs_its_token() -> Result {
    let computer = Computer::trusting()?;
    let variable = computer.token_variable()?;
    fs::write(computer.server().join("someone/shout/token"), "secret")?;
    computer.config("someone/shout", "main")?;
    computer.fails(&INSTALL, &format!("put an access token in {variable}"))?;
    let with = |token: &str| -> Result<Command> {
        let mut command = computer.command(&INSTALL)?;
        command.env(&variable, token);
        Ok(command)
    };
    fails(&mut with("wrong")?, "may not read it")?;
    let output = with("secret")?.output()?;
    assert!(output.status.success(), "{}", described(&output));
    assert!(!computer.lock()?.contains("secret"));
    // Another problem is not blamed on the token.
    computer.make_repository("empty")?;
    fs::write(computer.server().join("someone/empty/token"), "secret")?;
    computer.config("someone/empty", "main")?;
    fails(&mut with("secret")?, "no tag or branch")?;
    computer.config("someone/shout", "main")?;
    assert_eq!(computer.converts()?, "one hello");
    Ok(())
}

#[test]
fn a_plugin_may_be_in_a_folder() -> Result {
    let computer = Computer::trusting()?;
    let inside = [
        ("plugins/shout/md-export-plugin.yaml", MANIFEST),
        ("plugins/shout/plugin.js", "import '../shared.js';"),
        ("plugins/shared.js", &plugin("inside")),
    ];
    computer.commit("shout", &inside)?;
    computer.config_with("someone/shout", "main", "    path: ./plugins/shout/\n")?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "inside hello");
    for (path, message) in [
        ("missing", "has no folder"),
        ("../shout", "is not a path that stays inside"),
        ("plugins", "has no md-export-plugin.yaml"),
    ] {
        computer.config_with("someone/shout", "main", &format!("    path: {path}\n"))?;
        fs::remove_file(computer.project().join("md-export.lock")).ok();
        computer.fails(&INSTALL, message)?;
    }
    Ok(())
}

#[test]
fn a_download_is_the_same_each_time() -> Result {
    let computer = Computer::trusting()?;
    let first = zipped(&[
        ("plugin.js", &plugin("zip")),
        ("md-export-plugin.yaml", "no"),
    ])?;
    let url = computer.publish("someone/built-1.zip", &first)?;
    let other = computer.publish("someone/other.zip", b"for another platform")?;
    computer.needs_download(&format!(
        "  {}: {{ url: '{url}' }}\n  any: {{ url: '{other}' }}\n",
        platform()
    ))?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "zip hello");
    let lock = computer.lock()?;
    assert!(lock.contains(&checksum(&first)), "{lock}");

    computer.publish(
        "someone/built-1.zip",
        &zipped(&[("plugin.js", &plugin("changed"))])?,
    )?;
    computer.succeeds(&INSTALL)?;
    fs::remove_dir_all(computer.store())?;
    computer.fails(&INSTALL, "has changed since it was first installed")?;
    assert_eq!(computer.lock()?, lock);
    computer.fails(&["convert", "page.md"], MISSING)
}

#[test]
fn a_checksum_in_the_manifest_counts() -> Result {
    let computer = Computer::trusting()?;
    let archive = tarred(&[("./plugin.js", &plugin("tar"))])?;
    let url = computer.publish("someone/built.tar.gz", &archive)?;
    let line = |sum: &str| format!("  any: {{ url: '{url}', sha256: '{sum}' }}\n");
    computer.needs_download(&line(&checksum(b"something else")))?;
    computer.fails(&INSTALL, "does not have the checksum in the manifest")?;
    let manifest = format!("{MANIFEST}downloads:\n{}", line(&checksum(&archive)));
    computer.commit("built", &[("md-export-plugin.yaml", &manifest)])?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "tar hello");
    assert!(!computer.lock()?.contains("downloads"));
    Ok(())
}

#[test]
fn a_bad_download_installs_nothing() -> Result {
    let computer = Computer::trusting()?;
    let outside = tarred(&[("../../outside", "x")])?;
    let good = zipped(&[("plugin.js", &plugin("zip"))])?;
    let address = &computer.address;
    computer.publish("someone/outside.tgz", &outside)?;
    computer.publish("someone/plain.exe", b"MZ")?;
    computer.publish("someone/broken.zip", b"not a zip")?;
    computer.publish("else/good.zip", &good)?;
    computer.make_repository("built")?;
    let elsewhere = if platform() == "windows-x64" {
        "linux-x64"
    } else {
        "windows-x64"
    };
    for (platform, path, message) in [
        (
            "any",
            "someone/outside.tgz",
            "is not a path that stays inside",
        ),
        ("any", "someone/plain.exe", "is not a .zip"),
        ("any", "someone/broken.zip", "broken.zip: "),
        ("any", "someone/missing.zip", "404"),
        ("any", "else/good.zip", "is not from"),
        (elsewhere, "someone/good.zip", "has no download for"),
        ("amiga", "someone/good.zip", "downloads.amiga: unknown"),
    ] {
        let manifest =
            format!("{MANIFEST}downloads:\n  {platform}: {{ url: '{address}/{path}' }}\n");
        computer.commit("built", &[("md-export-plugin.yaml", &manifest)])?;
        computer.config("someone/built", "main")?;
        computer.fails(&INSTALL, message)?;
        assert!(computer.lock().is_err(), "{path}");
        assert_eq!(fs::read_dir(computer.store())?.count(), 0, "{path}");
    }
    Ok(())
}

#[test]
fn a_repository_may_move_but_not_to_http() -> Result {
    let computer = Computer::trusting()?;
    computer.trust(&["moved", "insecure"])?;
    computer.config("moved/shout", "main")?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "one hello");
    // It would work there, if it were allowed.
    computer.config("insecure/shout", "main")?;
    computer.fails(&INSTALL, "cannot fetch from")?;
    computer.publish(
        "someone/built.zip",
        &zipped(&[("plugin.js", &plugin("zip"))])?,
    )?;
    // Trusted as one place, as a download must be from the same as its repository.
    let host = computer.address.trim_start_matches("https://");
    let trust = format!("{{\"version\": 2, \"directories\": [], \"sources\": [\"{host}\"]}}");
    fs::write(
        computer.home.path().join("config/md-export/trust.json"),
        trust,
    )?;
    let address = &computer.address;
    computer.needs_download(&format!(
        "  any: {{ url: '{address}/insecure/built.zip' }}\n"
    ))?;
    computer.fails(&INSTALL, "cannot download")
}

#[test]
fn a_token_stays_with_its_host() -> Result {
    let computer = Computer::trusting()?;
    computer.trust(&["elsewhere", "moved"])?;
    let variable = computer.token_variable()?;
    let install = || -> Result<Output> {
        let mut command = computer.command(&INSTALL)?;
        Ok(command.env(&variable, "secret").output()?)
    };
    fs::write(computer.server().join("someone/shout/token"), "secret")?;
    // One that has moved on the same host still gets it.
    computer.config("moved/shout", "main")?;
    let output = install()?;
    assert!(output.status.success(), "{}", described(&output));

    computer.config("elsewhere/shout", "main")?;
    assert!(!install()?.status.success());
    let archive = zipped(&[("plugin.js", &plugin("zip"))])?;
    computer.publish("someone/built.zip", &archive)?;
    let address = &computer.address;
    computer.make_repository("built")?;
    let manifest =
        format!("{MANIFEST}downloads:\n  any: {{ url: '{address}/elsewhere/built.zip' }}\n");
    computer.commit("built", &[("md-export-plugin.yaml", &manifest)])?;
    computer.config("elsewhere/built", "main")?;
    let output = install()?;
    assert!(output.status.success(), "{}", described(&output));

    let logins = fs::read_to_string(computer.server().join("logins"))?;
    for path in ["someone/shout/info/refs", "someone/built.zip"] {
        assert!(logins.contains(path), "{logins}");
    }
    assert!(
        logins.lines().all(|line| line.ends_with(" null")),
        "{logins}"
    );
    Ok(())
}

#[test]
fn a_commit_in_the_config_beats_the_lock_file() -> Result {
    let (computer, first, second) = Computer::with_two_commits()?;
    computer.config("someone/shout", &first)?;
    computer.succeeds(&INSTALL)?;
    computer.config("someone/shout", &second)?;
    computer.succeeds(&INSTALL)?;
    let changed = computer.lock()?.replace(
        &format!("\"commit\": \"{second}"),
        &format!("\"commit\": \"{first}"),
    );
    fs::write(computer.project().join("md-export.lock"), changed)?;
    computer.fails(&["convert", "page.md"], MISSING)?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "two hello");
    Ok(())
}

/// Two branches may be one file on this disk, or a file and a folder.
#[test]
fn names_of_branches_may_clash() -> Result {
    let (computer, first, second) = Computer::with_two_commits()?;
    // Not with `git branch`, which has the same trouble.
    let names = ["Feat/x", "Fix", "feat", "fix"];
    let packed = names.map(|name| format!("{first} refs/heads/{name}\n"));
    let packed = format!("# pack-refs with: sorted \n{}", packed.concat());
    fs::write(
        computer.server().join("someone/shout/.git/packed-refs"),
        packed,
    )?;
    // Not where any of them leads, so that all are fetched.
    computer.commit("shout", &[("plugin.js", &plugin("three"))])?;
    computer.config("someone/shout", &second)?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.converts()?, "two hello");
    Ok(())
}

#[test]
fn one_that_fails_does_not_undo_the_others() -> Result {
    let computer = Computer::trusting()?;
    let address = &computer.address;
    let more = format!("  wrong:\n    git: {address}/someone/shout\n    ref: main\n");
    computer.config_with("someone/shout", "main", &more)?;
    for command in ["install", "update"] {
        computer.fails(
            &[command, "--yes"],
            "plugins.wrong.git: the plugin there is \"shout\"",
        )?;
    }
    computer.fails(&INSTALL, "plugins.wrong.git: the plugin there is \"shout\"")?;
    let lock = computer.lock()?;
    assert!(
        lock.contains("\"shout\"") && !lock.contains("\"wrong\""),
        "{lock}"
    );
    computer.config("someone/shout", "main")?;
    assert_eq!(computer.converts()?, "one hello");
    Ok(())
}

#[test]
fn another_folder_has_a_download_of_its_own() -> Result {
    let computer = Computer::trusting()?;
    computer.make_repository("both")?;
    for name in ["a", "b"] {
        let archive = zipped(&[("plugin.js", &plugin(name))])?;
        let url = computer.publish(&format!("someone/{name}.zip"), &archive)?;
        let manifest = format!("{MANIFEST}downloads:\n  any: {{ url: '{url}' }}\n");
        computer.commit(
            "both",
            &[(&format!("{name}/md-export-plugin.yaml"), &manifest)],
        )?;
    }
    for name in ["a", "b"] {
        computer.config_with("someone/both", "main", &format!("    path: {name}\n"))?;
        computer.succeeds(&INSTALL)?;
        assert_eq!(computer.converts()?, format!("{name} hello"));
    }
    Ok(())
}

#[test]
fn trusting_one_repository_is_not_trusting_its_owner() -> Result {
    let computer = Computer::new()?;
    computer.trust(&["someone/built"])?;
    let url = computer.publish("someone/other/built.zip", b"never asked for")?;
    computer.needs_download(&format!("  any: {{ url: '{url}' }}\n"))?;
    computer.fails(&INSTALL, "someone/built")?;
    computer.config("someone/shout", "main")?;
    computer.fails(&INSTALL, "is not trusted")
}

#[cfg(unix)]
#[test]
fn a_config_folder_it_cannot_write_to_is_known_first() -> Result {
    use std::os::unix::fs::PermissionsExt;
    let computer = Computer::trusting()?;
    computer.config("someone/shout", "main")?;
    let set = |mode| fs::set_permissions(computer.project(), fs::Permissions::from_mode(mode));
    set(0o555)?;
    // An administrator may write there all the same, as in a container.
    let is_allowed = fs::write(computer.project().join("try"), "").is_ok();
    let result = computer.fails(&INSTALL, "cannot write md-export.lock");
    set(0o755)?;
    if !is_allowed {
        result?;
        assert!(!computer.store().exists());
    }
    Ok(())
}

/// As in a container that has the project, but not what it uses.
#[cfg(unix)]
#[test]
fn what_the_lock_file_has_already_needs_no_other_one() -> Result {
    use std::os::unix::fs::PermissionsExt;
    let computer = Computer::trusting()?;
    computer.config("someone/shout", "main")?;
    computer.succeeds(&INSTALL)?;
    fs::remove_dir_all(computer.store())?;
    let set = |mode| fs::set_permissions(computer.project(), fs::Permissions::from_mode(mode));
    set(0o555)?;
    let result = computer.succeeds(&INSTALL);
    set(0o755)?;
    result?;
    computer.converts()?;
    Ok(())
}

#[test]
fn a_lock_file_holds_only_what_the_config_does() -> Result {
    let computer = Computer::trusting()?;
    computer.config("someone/shout", "main")?;
    computer.succeeds(&INSTALL)?;
    let lock = computer.lock()?;
    let path = computer.project().join("md-export.lock");
    let extra = lock.replacen("\"shout\"", "\"old\"", 1);
    fs::write(&path, extra)?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.lock()?, lock);
    for (from, to, message) in [
        (
            "\"version\": 1",
            "\"version\": 2",
            "version 2 is not supported",
        ),
        (
            "\"commit\": \"",
            "\"commit\": \"../",
            "is not 40 hexadecimal digits",
        ),
        ("{", "", "md-export.lock: "),
    ] {
        fs::write(&path, lock.replacen(from, to, 1))?;
        computer.fails(&["convert", "page.md"], message)?;
        computer.fails(&INSTALL, message)?;
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_program_may_run_and_links_are_left_out() -> Result {
    let computer = Computer::trusting()?;
    let manifest = "contract: 1\nname: shout\nkind: renderer\nformat: shout\ncommand: [./shout]\n";
    let program = "#!/bin/sh\nPATH=/usr/bin:/bin\ncat > /dev/null\necho '{\"contract\": 1, \"output\": \"aGk=\"}'\n";
    let archive = zipped(&[("shout", program)])?;
    let url = computer.publish("someone/built.zip", &archive)?;
    computer.make_repository("built")?;
    std::os::unix::fs::symlink("/etc/hosts", computer.server().join("someone/built/link"))?;
    let manifest = format!("{manifest}downloads:\n  any: {{ url: '{url}' }}\n");
    computer.commit("built", &[("md-export-plugin.yaml", &manifest)])?;
    computer.config("someone/built", "main")?;
    let output = computer.command(&INSTALL)?.output()?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("\"link\" is not an ordinary file"),
        "{stderr}"
    );
    assert_eq!(computer.converts()?, "hi");
    Ok(())
}
