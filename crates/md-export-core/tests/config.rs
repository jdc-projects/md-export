use std::{fs, path::Path};

use jiff::Timestamp;
use md_export_core::{
    Allowed, Config, Directory, Error, GitPlugin, GitSource, Installed, SettingsFormat, check,
    convert, git_plugins,
};
use tempfile::TempDir;

fn read(text: &str, format: SettingsFormat, folder: &Path) -> Result<Config, Error> {
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/installed");
    Config::parse(
        text,
        format,
        folder,
        Allowed::Any,
        &Installed::read(&installed)?,
        &|_| Err("not installed".into()),
    )
}

/// Reads the settings in both formats, which must give the same result.
fn parse_in(folder: &Path, text: &str) -> Result<Config, Error> {
    let text = format!("version = 1\n{text}");
    let config = read(&text, SettingsFormat::Toml, folder);
    let same = read(&to_yaml(&text), SettingsFormat::Yaml, folder);
    match (&config, &same) {
        (Ok(config), Ok(same)) => assert_eq!(in_toml(config), in_toml(same)),
        (Err(error), Err(same)) => assert_eq!(error.to_string(), same.to_string()),
        _ => panic!("{config:?} in TOML but {same:?} in YAML"),
    }
    config
}

fn parse(text: &str) -> Result<Config, Error> {
    parse_in(Path::new(""), text)
}

/// JSON is YAML too, but for some characters.
fn to_yaml(text: &str) -> String {
    let table: toml::Table = toml::from_str(text).unwrap();
    let json = serde_json::to_string(&table).unwrap();
    ['\u{7f}', '\u{9b}', '\u{ffff}']
        .into_iter()
        .fold(json, |json, c| {
            json.replace(c, &format!("\\u{:04x}", u32::from(c)))
        })
}

/// What the settings are, whichever format they came from.
fn in_toml(config: &Config) -> String {
    format!("{config:?}").replace("format: Yaml", "format: Toml")
}

fn yaml(text: &str) -> Result<Config, Error> {
    read(text, SettingsFormat::Yaml, Path::new(""))
}

fn expect_errors(cases: &[(&str, &str)]) {
    for (text, expected) in cases {
        let error = error(text);
        assert!(error.starts_with(expected), "{text}: {error}");
    }
}

fn error(text: &str) -> String {
    parse(text).expect_err(text).to_string()
}

const YAML: &str = r#"version: 1  # my file
on_error: "fail"  # default
picture_resolution: 300  # default
design: "plain"  # default
fonts: []  # default
variables: {}  # default
plugins:
  print:
    enabled: true  # default
    options:
      paper: "a5"  # my file
      page_numbers: true  # default
    priority: -1  # default
    timeout: "10m"  # default
  shapes:
    enabled: true  # default
    options:
      theme: "default"  # default
      shadows: false  # default
      config:
        pie: {}  # my file
        flowchart:
          a b: 1.5  # my file
    priority: 0  # default
    timeout: "60s"  # default
jobs:
  z:
    files: ["b.md"]  # my file
    exclude: []  # default
    output: "z.zip"  # my file
    mode: "zip"  # default
    strict: false  # default
    variables: {}  # default
    options:
      print:
        paper: "a6"  # my file
upgrade_check: true  # default
"#;

const TOML: &str = r#"version = 1  # my file
on_error = "fail"  # default
picture_resolution = 300  # default
design = "plain"  # default
fonts = []  # default
variables = {}  # default
plugins.print.enabled = true  # default
plugins.print.options.paper = "a5"  # my file
plugins.print.options.page_numbers = true  # default
plugins.print.priority = -1  # default
plugins.print.timeout = "10m"  # default
plugins.shapes.enabled = true  # default
plugins.shapes.options.theme = "default"  # default
plugins.shapes.options.shadows = false  # default
plugins.shapes.options.config.pie = {}  # my file
plugins.shapes.options.config.flowchart."a b" = 1.5  # my file
plugins.shapes.priority = 0  # default
plugins.shapes.timeout = "60s"  # default
jobs.z.files = ["b.md"]  # my file
jobs.z.exclude = []  # default
jobs.z.output = "z.zip"  # my file
jobs.z.mode = "zip"  # default
jobs.z.strict = false  # default
jobs.z.variables = {}  # default
jobs.z.options.print.paper = "a6"  # my file
upgrade_check = true  # default
"#;

/// The description can itself be used as a config.
#[test]
fn values_come_from_the_file_then_the_defaults() {
    for (text, format) in [(YAML, SettingsFormat::Yaml), (TOML, SettingsFormat::Toml)] {
        let given: Vec<_> = text
            .lines()
            .filter(|line| !line.ends_with("# default"))
            .collect();
        let config = read(&given.join("\n"), format, Path::new(""));
        // YAML needs the tables left empty by this to go too.
        if format == SettingsFormat::Toml {
            assert_eq!(config.unwrap().describe("my file"), text);
        }
        let again = read(text, format, Path::new("")).unwrap();
        assert_eq!(
            again.describe("my file"),
            text.replace("# default", "# my file")
        );
    }
}

#[test]
fn yaml_shows_what_is_default() {
    let text = "version: 1\nplugins:\n  shapes: {options: {config: {pie: {}, flowchart: {a b: 1.5}}}}\n  print:\n    options:\n      paper: a5\njobs: {z: {output: z.zip, files: [b.md], options: {print: {paper: a6}}}}";
    assert_eq!(yaml(text).unwrap().describe("my file"), YAML);
}

#[test]
fn yaml_mistakes_name_the_key_or_line() {
    let print = "version: 1\nplugins:\n  print:\n    ";
    for (text, expected) in [
        ("", "version: missing; add `version: 1`"),
        ("# nothing", "version: missing"),
        ("version: 2", "version: 2 is not supported, only 1"),
        ("version: 1.0", "version: 1.0 is not supported"),
        ("just text", "version: missing"),
        ("- 1", "version: missing"),
        ("version: 2\nnew:", "version: 2 is not supported"),
        ("version: 1\n1: a\n\"1\": b", "line 1: \"1\" is there twice"),
        ("version: 1\n~: a", "line 2: a key is empty"),
        (
            "version: 1\non_error: .inf",
            "line 2: .inf is not a number to use here",
        ),
        ("version: 1\non_error: 0755", "on_error: must be"),
        ("version: 1\non_error: 1_000", "on_error: must be"),
        (
            "version: 1\non_error: 1000",
            "on_error: expected a string, not a number",
        ),
        ("version: 1\non_error:", "on_error: empty"),
        ("version: 1\nplugins: [~]", "plugins: empty"),
        (
            "version: 1\nplugins:\n  shapes:\n    options:\n      config:\n        themeVariables:\n          lineColor: #ff0000",
            "plugins.shapes.options.config.themeVariables.lineColor: empty; a value that starts with `#`",
        ),
        (&format!("{print}options: &a {{}}"), "line 4: anchors"),
        (&format!("{print}options: *a"), "line 4: anchors"),
        (&format!("{print}<<: {{}}"), "line 4: `<<` is not allowed"),
        (
            &format!("{print}options: !mine {{}}"),
            "line 4: unsupported tag",
        ),
        (
            &format!("{print}enabled: true\n    enabled: true"),
            "line 5: \"enabled\" is there twice",
        ),
        (
            &format!("{print}enabled: yes"),
            "plugins.print.enabled: expected true or false, not a string",
        ),
        ("version: 1\n---\nversion: 1", "line 3: only one"),
        ("version: 1\nplugins: {", "line 2: "),
        (
            &format!("version: 1\nplugins: {}", "[".repeat(100_000)),
            "line 2: ",
        ),
        (
            &format!(
                "version: 1\nplugins:\n  shapes:\n    options:\n      config:\n        a: {}",
                "{a: ".repeat(100_000)
            ),
            "line 6: ",
        ),
    ] {
        let error = yaml(text).expect_err(text).to_string();
        assert!(error.starts_with(expected), "{text:.200}: {error}");
    }
}

#[test]
fn needs_a_version_it_knows() {
    for (text, expected) in [
        ("", "version: missing; add `version = 1`"),
        (
            "new = 1\nversion = 2",
            "version: 2 is not supported, only 1",
        ),
        ("version = '1'", "version: \"1\" is not supported, only 1"),
        (
            "version = 1\n\na = [",
            "line 3: unclosed array, expected `]`",
        ),
        (
            "version = 1\na = 00:00:30",
            "a: a date or time needs quotes",
        ),
        (
            "version = 1\n[a]\nb = [inf]",
            "a.b: inf is not a number to use here",
        ),
    ] {
        let error = read(text, SettingsFormat::Toml, Path::new("")).unwrap_err();
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn unusual_keys_and_values_can_be_read_back() {
    let settings = r#""a\u007f\"b\n" = "\u007f\u0085\u009b\uffff\n"
"<<" = 1
"" = "x"
"null" = "null"
"1" = "1"
"a: b" = "a: b"
"a #b" = "a #b"
"- a" = [{ b = [] }]
"true" = "yes"
"é" = 1e100
"#;
    let text = format!("[plugins.shapes.options.config]\n{settings}");
    let config = parse(&text).unwrap();
    let toml = config.describe("x");
    let again = read(&toml, SettingsFormat::Toml, Path::new("")).unwrap();
    assert_eq!(again.describe("x"), toml.replace("# default", "# x"));

    let config = yaml(&to_yaml(&format!("version = 1\n{text}"))).unwrap();
    let text = config.describe("x");
    let again = yaml(&text).unwrap();
    assert_eq!(again.describe("x"), text.replace("# default", "# x"));
}

#[test]
fn the_extension_gives_the_format() {
    for (name, expected) in [
        ("a.yaml", Some(SettingsFormat::Yaml)),
        ("a.toml/b.YML", Some(SettingsFormat::Yaml)),
        ("a.Toml", Some(SettingsFormat::Toml)),
        ("a.json", None),
        ("yaml", None),
    ] {
        assert_eq!(SettingsFormat::of(name.as_ref()), expected, "{name}");
    }
}

#[test]
fn accepts_what_is_right() {
    for text in [
        "",
        "plugins.shapes.enabled = false",
        "plugins.shapes = { timeout = '24h', priority = -5 }",
        "plugins.shapes.options.config = { pie = { textPosition = 1 } }",
        "plugins.print.enabled = false",
    ] {
        parse(text).expect(text);
    }
}

#[test]
fn mistakes_name_the_key() {
    expect_errors(&[
        ("on_errors = 1", "on_errors: unknown"),
        ("on_error = 'stop'", "on_error: must be"),
        ("picture_resolution = 'full'", "picture_resolution: must be"),
        ("picture_resolution = 0", "picture_resolution: must be"),
        ("transforms = ['shapes']", "transforms: unknown"),
        ("plugins = 1", "plugins: expected a table, not a number"),
        (
            "plugins.shapez = {}",
            "plugins.shapez: needs a `path` or `git`, as md-export comes only with: print, shapes",
        ),
        (
            "plugins.'a b' = {}",
            "plugins.\"a b\": needs a `path` or `git`",
        ),
        ("plugins.a = 1", "plugins.a: needs a `path` or `git`"),
        ("plugins.shapes = 1", "plugins.shapes: expected a table"),
        ("plugins.a.path = 1", "plugins.a.path: expected a string"),
        ("plugins.a.path = 'none'", "a: "),
        (
            "plugins.print.enabled = 1",
            "plugins.print.enabled: expected true or false",
        ),
        (
            "plugins.print.options.papr = 1",
            "plugins.print.options.papr: unknown",
        ),
        (
            "plugins.print.options.paper = 4",
            "plugins.print.options.paper: expected a string",
        ),
        (
            "plugins.print.priority = '1'",
            "plugins.print.priority: expected a number",
        ),
        (
            "plugins.print.priority = 1.5",
            "plugins.print.priority: must be a whole number",
        ),
        (
            "plugins.shapes.timeout = 1",
            "plugins.shapes.timeout: expected a string",
        ),
        (
            "plugins.shapes.timeout = '0s'",
            "plugins.shapes.timeout: \"0s\" is not a time",
        ),
        (
            "plugins.shapes.timeout = '-1s'",
            "plugins.shapes.timeout: \"-1s\" is not a time",
        ),
        (
            "plugins.shapes.timeout = '25h'",
            "plugins.shapes.timeout: \"25h\" is not a time",
        ),
        (
            "plugins.shapes.timeout = '60'",
            "plugins.shapes.timeout: \"60\" is not a time",
        ),
    ]);
}

const TRANSFORM: &str = "contract: 1\nname: other\nkind: transform\ncommand: [x]\nmatch: [{type: code, lang: Shapes}]\n";
const RENDERER: &str = "contract: 1\nname: other\nkind: renderer\ncommand: [x]\nformat: txt\n";

/// A directory with a plugin in `other`.
fn with_plugin(manifest: &str) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("other")).unwrap();
    write_manifest(&folder, "yaml", manifest);
    folder
}

fn write_manifest(folder: &TempDir, extension: &str, text: &str) {
    let name = format!("other/md-export-plugin.{extension}");
    fs::write(folder.path().join(name), text).unwrap();
}

fn expect_manifest_error(manifest: &str, expected: &str) {
    let folder = with_plugin(manifest);
    let error = parse_in(folder.path(), "plugins.other.path = 'other'").expect_err(manifest);
    let error = error.to_string();
    assert!(error.starts_with("other: "), "{error}");
    assert!(error.contains(expected), "{manifest}: {error}");
}

#[test]
fn a_mistake_in_a_manifest_names_the_file() {
    for (manifest, expected) in [
        ("", "lacks `contract`"),
        ("contract: 2\nnew: 1", "uses contract 2, not 1"),
        ("contract: 1\nname:", "name: empty"),
        ("contract: 1\n  name: a", "line 2: "),
        (
            &TRANSFORM.replace("name: other", "name: another"),
            "the plugin there is \"another\"",
        ),
        (&format!("{TRANSFORM}new: 1"), "unknown field `new`"),
    ] {
        expect_manifest_error(manifest, expected);
    }
}

#[test]
fn a_manifest_says_what_the_plugin_does_and_how_to_start_it() {
    for (manifest, expected) in [
        (
            &format!("{TRANSFORM}format: x"),
            "a transform needs `match`, not `format`",
        ),
        (
            &TRANSFORM.replace("match", "#"),
            "a transform needs `match`",
        ),
        (
            &format!("{TRANSFORM}images: [image/gif]"),
            "only a renderer can have `images`",
        ),
        (
            &format!("{RENDERER}images: [image/bmp]"),
            "unknown variant `image/bmp`",
        ),
        (
            &format!("{RENDERER}match: [{{type: code}}]"),
            "a renderer needs `format`, not `match`",
        ),
        (
            &RENDERER.replace("format", "#"),
            "a renderer needs `format`",
        ),
        (
            &RENDERER.replace("txt", "../x"),
            "\"../x\" is not lowercase",
        ),
        (&TRANSFORM.replace("lang", "langs"), "unknown field `langs`"),
        (
            &TRANSFORM.replace("code", "Code"),
            "cannot match type \"Code\"",
        ),
        (
            &TRANSFORM.replace("code", "text"),
            "\"text\" has no `lang` to match",
        ),
        (
            &RENDERER.replace("command", "#"),
            "needs either `command`, or `runtime` and `main`",
        ),
        (
            &format!("{RENDERER}runtime: bun\nmain: x"),
            "needs either `command`",
        ),
        (
            &RENDERER.replace("command: [x]", "runtime: bun"),
            "needs either `command`",
        ),
        (
            &RENDERER.replace("command: [x]", "runtime: perl\nmain: x"),
            "unknown variant `perl`",
        ),
    ] {
        expect_manifest_error(manifest, expected);
    }
}

#[test]
fn a_plugin_has_one_manifest_in_either_format() {
    let folder = with_plugin(TRANSFORM);
    let settings = "plugins.other = { path = './other', priority = 1 }";
    let from_yaml = parse_in(folder.path(), settings).unwrap();

    write_manifest(&folder, "toml", "");
    let error = parse_in(folder.path(), settings).unwrap_err().to_string();
    let expected = "has both md-export-plugin.yaml and md-export-plugin.toml; remove one";
    assert!(error.contains(expected), "{error}");

    fs::remove_file(folder.path().join("other/md-export-plugin.yaml")).unwrap();
    let toml = "contract = 1\nname = 'other'\nkind = 'transform'\ncommand = ['x']\nmatch = [{ type = 'code', lang = 'Shapes' }]";
    write_manifest(&folder, "toml", toml);
    let from_toml = parse_in(folder.path(), settings).unwrap();
    assert_eq!(format!("{from_yaml:?}"), format!("{from_toml:?}"));
}

#[test]
fn a_manifest_suggests_settings() {
    let manifest =
        "enabled: false\npriority: 3\ntimeout: 5m\ndefaults: {a: 1}\nrequired: [server]\n";
    let folder = with_plugin(&format!("{TRANSFORM}{manifest}"));
    let text = "plugins.other.path = 'other'";
    let shown = parse_in(folder.path(), text).unwrap().describe("mine");
    for expected in [
        "plugins.other.enabled = false  # default",
        "plugins.other.options.a = 1  # default",
        "plugins.other.path = \"other\"  # mine",
        "plugins.other.priority = 3  # default",
        "plugins.other.timeout = \"5m\"  # default",
    ] {
        assert!(
            shown.lines().any(|line| line == expected),
            "{expected}: {shown}"
        );
    }
    assert!(!shown.contains("server"), "{shown}");

    let text = format!("{text}\nplugins.other.enabled = true");
    let error = parse_in(folder.path(), &text).unwrap_err().to_string();
    assert_eq!(
        error,
        "plugins.other.options.server: needed, as it has no default"
    );
    let text = format!("{text}\nplugins.other.options.server = 'x'");
    parse_in(folder.path(), &text).unwrap();
}

#[test]
fn two_plugins_that_want_the_same_need_different_priorities() {
    for (manifest, other, priority) in [(TRANSFORM, "shapes", 0), (RENDERER, "print", -1)] {
        let folder = with_plugin(manifest);
        let with = |settings: &str| {
            let text = format!("plugins.other = {{ path = 'other', {settings} }}");
            parse_in(folder.path(), &text)
        };
        let error = with(&format!("priority = {priority}"))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(".priority: ") && error.contains("change one"),
            "{error}"
        );
        assert!(error.contains("other") && error.contains(other), "{error}");
        with(&format!("priority = {priority}, enabled = false")).unwrap();
        with("priority = 1").unwrap();
    }
    // One that wants all code blocks only comes before or after, by its name.
    let folder = with_plugin(&TRANSFORM.replace(", lang: Shapes", ""));
    parse_in(folder.path(), "plugins.other.path = 'other'").unwrap();
}

/// What the default config says of the plugin that was there is not meant for its replacement.
#[test]
fn a_path_replaces_a_plugin_that_comes_with_md_export() {
    let folder = with_plugin(&RENDERER.replace("other", "print"));
    let config = parse_in(folder.path(), "plugins.print.path = 'other'").unwrap();
    let shown = config.describe("mine");
    assert!(!shown.contains("options.paper"), "{shown}");
    assert_eq!(config.formats(), ["txt"]);
}

#[test]
fn a_broken_installation_is_an_error() {
    let folder = tempfile::tempdir().unwrap();
    let error = Installed::read(folder.path()).unwrap_err().to_string();
    assert!(error.starts_with("installation: "), "{error}");
}

#[test]
fn mistakes_in_jobs_name_the_key() {
    for (given, expected) in [
        ("jobs = 1", "jobs: expected a table, not a number"),
        ("jobs.a = 1", "jobs.a: expected a table, not a number"),
        ("jobs.a.output = 'a.zip'", "jobs.a.files: needed"),
        ("jobs.a.files = ['a.md']", "jobs.a.output: needed"),
        (
            "jobs.a.files = 'a.md'",
            "jobs.a.files: expected an array, not a string",
        ),
    ] {
        assert!(
            error(given).starts_with(expected),
            "{given}: {}",
            error(given)
        );
    }
    let error = error("jobs.a = { files = ['a.md'], output = 'a' }");
    assert!(
        error.starts_with("jobs.a.output: must end in .zip"),
        "{error}"
    );
}

#[test]
fn mistakes_in_a_setting_of_a_job_name_the_key() {
    let right = "jobs.a.files = ['a.md']\njobs.a.output = 'a.zip'\n";
    parse(right).unwrap();
    for (given, expected) in [
        (
            "nope = 1",
            "jobs.a.nope: unknown; expected one of: files, exclude, output",
        ),
        (
            "exclude = [1]",
            "jobs.a.exclude: expected strings, not a number",
        ),
        ("exclude = ['']", "jobs.a.exclude: \"\": must not be empty"),
        (
            "exclude = ['a[']",
            "jobs.a.exclude: \"a[\": invalid range pattern",
        ),
        (
            "exclude = ['*/../a']",
            "jobs.a.exclude: \"*/../a\": has `..` after a wildcard",
        ),
        (
            "format = 'nope'",
            "jobs.a.format: no plugin writes \"nope\", only: ",
        ),
        (
            "image_root = 1",
            "jobs.a.image_root: expected a string, not a number",
        ),
        ("image_root = ''", "jobs.a.image_root: must not be empty"),
        ("date = 'soon'", "jobs.a.date: \"soon\" is not a date"),
        ("lang = 'a'", "jobs.a.lang: \"a\" is not a language"),
        (
            "strict = 'yes'",
            "jobs.a.strict: expected true or false, not a string",
        ),
        (
            "on_error = 'stop'",
            "jobs.a.on_error: must be \"fail\" or \"warn\"",
        ),
        (
            "options.nope = {}",
            "jobs.a.options.nope: no such plugin, only: print, shapes",
        ),
        (
            "options.print = 1",
            "jobs.a.options.print: expected a table, not a number",
        ),
        (
            "options.print.nope = 1",
            "jobs.a.options.print.nope: unknown",
        ),
        (
            "options.print.paper = 1",
            "jobs.a.options.print.paper: expected a string",
        ),
    ] {
        let error = error(&format!("{right}jobs.a.{given}"));
        assert!(error.starts_with(expected), "{given}: {error}");
    }
}

#[test]
fn mistakes_in_the_mode_of_a_job_name_the_key() {
    let zip = "jobs.a = { files = ['a.md'], output = 'a.zip'";
    let combined = "jobs.a = { files = ['a.md'], mode = 'combined', output";
    for (given, expected) in [
        (
            format!("{zip}, mode = 'one' }}"),
            "jobs.a.mode: must be \"zip\", \"files\" or \"combined\"",
        ),
        (
            format!("{zip}, title = 'A' }}"),
            "jobs.a.title: only for `mode` \"combined\"",
        ),
        (
            format!("{zip}, author = 'A' }}"),
            "jobs.a.author: only for `mode` \"combined\"",
        ),
        (
            format!("{combined} = 'a.txt', author = [1] }}"),
            "jobs.a.author: expected strings",
        ),
        (
            format!("{combined} = 'a.nope' }}"),
            "jobs.a.output: no plugin writes \"nope\", only: ",
        ),
    ] {
        let error = error(&given);
        assert!(error.starts_with(expected), "{given}: {error}");
    }
}

/// Neither program of this installation exists.
#[test]
fn checking_starts_every_enabled_plugin() {
    for (settings, expected) in [
        ("", "shapes: cannot start "),
        ("plugins.shapes.enabled = false", "print: cannot start "),
    ] {
        let error = check(&parse(settings).unwrap()).unwrap_err().to_string();
        assert!(error.starts_with(expected), "{error}");
    }
}

#[test]
fn an_untrusted_config_only_uses_what_is_installed() {
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/installed");
    let installed = Installed::read(&installed).unwrap();
    let parse = |plugin: &str| {
        let text = format!("version = 1\nplugins.{plugin}");
        let folder = Path::new("");
        Config::parse(
            &text,
            SettingsFormat::Toml,
            folder,
            Allowed::Installed,
            &installed,
            &|_| Err("not installed".into()),
        )
    };
    parse("shapes.priority = 1").unwrap();
    for text in [
        "print.path = 'x'",
        "other = { path = 'x', enabled = false }",
        "other.path = 1",
    ] {
        let error = parse(text).unwrap_err();
        assert!(matches!(error, Error::Untrusted { .. }), "{text}: {error}");
    }
    // Who may add that one depends on where it is from, not on the config.
    let error = parse("other = { git = 'x', ref = 'y', path = 'z' }").unwrap_err();
    assert_eq!(error.to_string(), "plugins.other.git: not installed");
}

/// The command always looks for them first. Others that use the core may not.
#[test]
fn a_font_that_nobody_looked_for_is_an_error() {
    let folder = TempDir::new().unwrap();
    let plugin = folder.path().join("print");
    fs::create_dir(&plugin).unwrap();
    let manifest = "{ contract: 1, name: print, kind: renderer, format: txt, command: [node, x] }";
    fs::write(plugin.join("md-export-plugin.yaml"), manifest).unwrap();
    let text = "fonts = ['Inter']\nplugins.print.path = 'print'";
    let config = parse_in(folder.path(), text).unwrap();
    let files = Directory::new(folder.path(), folder.path()).unwrap();
    let made = convert("Text", "txt", Timestamp::UNIX_EPOCH, &files, &config);
    let error = made.err().unwrap().to_string();
    assert_eq!(error, "fonts: Inter: not installed");
}

#[test]
fn a_plugin_from_git_is_where_the_caller_says() {
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/installed");
    let text = "version = 1\nplugins.shapes = { git = 'x', ref = 'main', path = 'inside' }";
    let expected = GitPlugin {
        name: "shapes".into(),
        source: GitSource {
            git: "x".into(),
            reference: "main".into(),
            path: Some("inside".into()),
        },
    };
    let format = SettingsFormat::Toml;
    assert_eq!(
        git_plugins(text, format).unwrap(),
        std::slice::from_ref(&expected)
    );
    let config = Config::parse(
        text,
        format,
        Path::new("elsewhere"),
        Allowed::Installed,
        &Installed::read(&installed).unwrap(),
        &|plugin| {
            assert_eq!(*plugin, expected);
            Ok(installed.join("plugins/shapes"))
        },
    )
    .unwrap();
    let shown = config.describe("file");
    for line in ["path = \"inside\"", "git = \"x\"", "ref = \"main\""] {
        assert_eq!(shown.matches(line).count(), 1, "{line} in {shown}");
    }
}

#[test]
fn a_plugin_from_git_needs_an_address_and_a_ref() {
    for (plugin, expected) in [
        ("{ git = 'x' }", "git: needs a `ref` too"),
        ("{ ref = 'x' }", "ref: only with `git`"),
        (
            "{ git = 1, ref = 'x' }",
            "git: expected a string, not a number",
        ),
        (
            "{ git = 'x', ref = 1.2 }",
            "ref: expected a string, not a number",
        ),
    ] {
        let error = parse(&format!("plugins.shapes = {plugin}")).unwrap_err();
        let expected = format!("plugins.shapes.{expected}");
        assert!(error.to_string().starts_with(&expected), "{error}");
    }
}
