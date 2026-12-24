use md_export_core::{Config, Error, SettingsFormat, Trust, check};

/// Reads the settings in both formats, which must give the same result.
fn parse(text: &str, trust: Trust) -> Result<Config, Error> {
    let text = format!("version = 1\n{text}");
    let config = Config::parse(&text, SettingsFormat::Toml, trust);
    let same = Config::parse(&to_yaml(&text), SettingsFormat::Yaml, trust);
    match (&config, &same) {
        (Ok(config), Ok(same)) => assert_eq!(in_toml(config), in_toml(same)),
        (Err(error), Err(same)) => assert_eq!(error.to_string(), same.to_string()),
        _ => panic!("{config:?} in TOML but {same:?} in YAML"),
    }
    config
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
    Config::parse(text, SettingsFormat::Yaml, Trust::External)
}

fn expect_errors(cases: &[(&str, &str)]) {
    for (text, expected) in cases {
        let error = error(text);
        assert!(error.starts_with(expected), "{text}: {error}");
    }
}

fn error(text: &str) -> String {
    let result = parse(text, Trust::External).and_then(|config| check(&config));
    result.expect_err(text).to_string()
}

const YAML: &str = r#"on_error: "fail"  # default
plugins:
  mermaid:
    enabled: true  # default
    options:
      config:
        flowchart:
          a b: 1.5  # my file
        pie: {}  # my file
      shadows: false  # default
      theme: "default"  # default
    timeout: "60s"  # default
  pdf:
    enabled: true  # default
    options:
      code_theme: "light"  # default
      font: "Libertinus Serif"  # default
      font_size: "11pt"  # default
      margin: "20mm"  # default
      page_numbers: true  # default
      paper: "a5"  # my file
transforms: ["mermaid"]  # default
version: 1  # my file
"#;

const TOML: &str = r#"on_error = "fail"  # default
plugins.mermaid.enabled = true  # default
plugins.mermaid.options.config.flowchart."a b" = 1.5  # my file
plugins.mermaid.options.config.pie = {}  # my file
plugins.mermaid.options.shadows = false  # default
plugins.mermaid.options.theme = "default"  # default
plugins.mermaid.timeout = "60s"  # default
plugins.pdf.enabled = true  # default
plugins.pdf.options.code_theme = "light"  # default
plugins.pdf.options.font = "Libertinus Serif"  # default
plugins.pdf.options.font_size = "11pt"  # default
plugins.pdf.options.margin = "20mm"  # default
plugins.pdf.options.page_numbers = true  # default
plugins.pdf.options.paper = "a5"  # my file
transforms = ["mermaid"]  # default
version = 1  # my file
"#;

/// The description can itself be used as a config.
#[test]
fn values_come_from_the_file_then_the_defaults() {
    for (text, format) in [(YAML, SettingsFormat::Yaml), (TOML, SettingsFormat::Toml)] {
        let given: Vec<_> = text
            .lines()
            .filter(|line| !line.ends_with("# default"))
            .collect();
        let config = Config::parse(&given.join("\n"), format, Trust::BuiltIn);
        // YAML needs the tables left empty by this to go too.
        if format == SettingsFormat::Toml {
            assert_eq!(config.unwrap().describe("my file"), text);
        }
        let again = Config::parse(text, format, Trust::BuiltIn).unwrap();
        assert_eq!(
            again.describe("my file"),
            text.replace("# default", "# my file")
        );
    }
}

#[test]
fn yaml_shows_what_is_default() {
    let text = "version: 1\nplugins:\n  mermaid: {options: {config: {pie: {}, flowchart: {a b: 1.5}}}}\n  pdf:\n    options:\n      paper: a5";
    assert_eq!(yaml(text).unwrap().describe("my file"), YAML);
}

#[test]
fn yaml_mistakes_name_the_key_or_line() {
    let pdf = "version: 1\nplugins:\n  pdf:\n    ";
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
        ("version: 1\ntransforms: [~]", "transforms: empty"),
        (
            "version: 1\nplugins:\n  mermaid:\n    options:\n      config:\n        themeVariables:\n          lineColor: #ff0000",
            "plugins.mermaid.options.config.themeVariables.lineColor: empty; a value that starts with `#`",
        ),
        (&format!("{pdf}options: &a {{}}"), "line 4: anchors"),
        (&format!("{pdf}options: *a"), "line 4: anchors"),
        (&format!("{pdf}<<: {{}}"), "line 4: `<<` is not allowed"),
        (
            &format!("{pdf}options: !mine {{}}"),
            "line 4: unsupported tag",
        ),
        (
            &format!("{pdf}enabled: true\n    enabled: true"),
            "line 5: \"enabled\" is there twice",
        ),
        (
            &format!("{pdf}enabled: yes"),
            "plugins.pdf.enabled: expected true or false, not a string",
        ),
        ("version: 1\n---\nversion: 1", "line 3: only one"),
        ("version: 1\nplugins: {", "line 2: "),
        (
            &format!("version: 1\nplugins: {}", "[".repeat(100_000)),
            "line 2: ",
        ),
        (
            &format!(
                "version: 1\nplugins:\n  mermaid:\n    options:\n      config:\n        a: {}",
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
fn accepts_what_is_right() {
    for text in [
        "",
        "transforms = ['mermaid']",
        "transforms = []\nplugins.mermaid.enabled = false",
        "plugins.mermaid.timeout = '1m'",
        "plugins.mermaid.options.config = { pie = { textPosition = 1 } }",
        "plugins.pdf.enabled = false",
        "plugins.pdf.options = { paper = 'US-Letter', margin = '0.5 in', font = 'arimo', font_size = '0.5cm' }",
    ] {
        let config = parse(text, Trust::BuiltIn).expect(text);
        assert_eq!(check(&config).expect(text), [], "{text}");
    }
}

#[test]
fn mistakes_name_the_key() {
    expect_errors(&[
        ("on_errors = 1", "on_errors: unknown"),
        ("on_error = 'stop'", "on_error: must be"),
        ("plugins = 1", "plugins: expected a table, not a number"),
        ("plugins.mermiad = {}", "plugins.mermiad: needs a `path`"),
        ("plugins.'a b' = {}", "plugins.\"a b\": needs a `path`"),
        (
            "plugins.pdf.path = 'x'",
            "plugins.pdf.path: this name is reserved",
        ),
        ("plugins.pdf.timeout = '1s'", "plugins.pdf.timeout: unknown"),
        (
            "plugins.pdf.enabled = 1",
            "plugins.pdf.enabled: expected true or false",
        ),
        (
            "plugins.pdf.options.papr = 1",
            "plugins.pdf.options.papr: unknown",
        ),
        (
            "plugins.pdf.options.margin = 20",
            "plugins.pdf.options.margin: expected a string",
        ),
    ]);
}

#[test]
fn mistakes_in_the_order_or_time_limit_name_the_key() {
    expect_errors(&[
        ("transforms = 'mermaid'", "transforms: expected an array"),
        ("transforms = [1]", "transforms: 1 is not a name"),
        ("transforms = []", "transforms: lacks \"mermaid\""),
        (
            "transforms = ['pdf']",
            "transforms: \"pdf\" is not an enabled transform",
        ),
        (
            "transforms = ['mermaid', 'mermaid']",
            "transforms: \"mermaid\" is there twice",
        ),
        (
            "transforms = ['mermaid']\nplugins.mermaid.enabled = false",
            "transforms: \"mermaid\" is not an enabled",
        ),
        (
            "plugins.mermaid.timeout = '0s'",
            "plugins.mermaid.timeout: \"0s\" is not a time",
        ),
        (
            "plugins.mermaid.timeout = '-1s'",
            "plugins.mermaid.timeout: \"-1s\" is not a time",
        ),
        (
            "plugins.mermaid.timeout = '25h'",
            "plugins.mermaid.timeout: \"25h\" is not a time",
        ),
        (
            "plugins.mermaid.timeout = '60'",
            "plugins.mermaid.timeout: \"60\" is not a time",
        ),
    ]);
}

/// These come from the plugins, not from the core.
#[test]
fn plugins_check_their_options() {
    for (option, expected) in [
        ("pdf.options.margin = '4.9mm'", "needs 5mm for page numbers"),
        (
            "mermaid.options.config.fontTables = []",
            "cannot be changed",
        ),
        (
            "mermaid.options.config.pie.theme = 'nope'",
            "unknown theme \"nope\"",
        ),
        ("pdf.options.paper = 'a99'", "unknown paper"),
        ("pdf.options.margin = '20'", "\"20\" is not a length"),
        ("pdf.options.margin = 'infmm'", "\"infmm\" is not a length"),
        ("pdf.options.margin = '-1mm'", "must not be negative"),
        (
            "pdf.options.margin = '101mm'",
            "\"101mm\" does not leave 10mm",
        ),
        ("pdf.options.font = 'No Such Font'", "no font named"),
        ("pdf.options.font_size = '0.5pt'", "must be from 1pt"),
        ("pdf.options.font_size = '101pt'", "must be from 1pt"),
        (
            "pdf.options.code_theme = 'blue'",
            "must be \"light\" or \"dark\"",
        ),
        ("mermaid.options.theme = 'nope'", "unknown theme \"nope\""),
        ("mermaid.options.theme = 'auto'", "unknown theme \"auto\""),
        ("mermaid.options.theme = ''", "unknown theme \"\""),
        (
            "mermaid.options.config.theme = 'dark'",
            "belongs in the option",
        ),
        ("mermaid.options.config.secure = []", "cannot be changed"),
        ("mermaid.options.config.maxEdges = 1", "cannot be changed"),
        ("mermaid.options.config.output = {}", "cannot be changed"),
        (
            "mermaid.options.config.securityLevel = 'loose'",
            "cannot be changed",
        ),
    ] {
        let key = option.split(' ').next().unwrap();
        let error = error(&format!("plugins.{option}"));
        assert!(
            error.starts_with(&format!("plugins.{key}: {expected}")),
            "{option}: {error}"
        );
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
        let error = Config::parse(text, SettingsFormat::Toml, Trust::External).unwrap_err();
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn only_a_named_config_may_run_programs_or_wait_longer() {
    for text in [
        "plugins.other.path = 'x'",
        "plugins.other = { path = 'x', enabled = false }",
        "plugins.mermaid.timeout = '61s'",
        "plugins.mermaid = { timeout = '61s', enabled = false }",
    ] {
        let error = parse(text, Trust::BuiltIn).unwrap_err();
        assert!(matches!(error, Error::Untrusted { .. }), "{text}: {error}");
    }
    parse("plugins.mermaid.timeout = '61s'", Trust::External).unwrap();
}

#[test]
fn too_much_for_mermaid_to_check_is_a_config_error() {
    // YAML does not allow a key this long.
    let text = format!(
        "version = 1\nplugins.mermaid.options.config.{} = 1",
        "a".repeat(60_000)
    );
    let config = Config::parse(&text, SettingsFormat::Toml, Trust::External).unwrap();
    let error = check(&config).unwrap_err().to_string();
    assert!(
        error.starts_with("plugins.mermaid.options.config: "),
        "{error}"
    );
}

#[test]
fn reserved_settings_are_refused() {
    for name in [
        "secure",
        "securityLevel",
        "startOnLoad",
        "maxTextSize",
        "maxEdges",
        "suppressErrorRendering",
        "limits",
        "measurer",
        "deterministic",
        "idPrefix",
        "output",
        "linkSchemes",
        "imageLabels",
    ] {
        let key = format!("plugins.mermaid.options.config.{name}");
        assert_eq!(
            error(&format!("{key} = 1")),
            format!("{key}: cannot be changed")
        );
    }
}

#[test]
fn questionable_mermaid_settings_are_warnings() {
    for (setting, expected) in [
        ("nope = 1", "Unknown config key \"nope\"."),
        ("layout = 'elk'", "in a flowchart: Layout \"elk\""),
        (
            "flowchart.nodeSpacing = 1e9",
            "in a flowchart: Ignored flowchart.nodeSpacing",
        ),
    ] {
        let text = format!("plugins.mermaid.options.config.{setting}");
        let config = parse(&text, Trust::BuiltIn).unwrap();
        let warnings = check(&config).unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        let expected = format!("mermaid: {expected}");
        assert!(warnings[0].message.starts_with(&expected), "{warnings:?}");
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
    let text = format!("[plugins.mermaid.options.config]\n{settings}");
    let config = parse(&text, Trust::BuiltIn).unwrap();
    let toml = config.describe("x");
    let again = Config::parse(&toml, SettingsFormat::Toml, Trust::BuiltIn).unwrap();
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
