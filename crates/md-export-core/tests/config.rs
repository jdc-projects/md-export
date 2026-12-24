use md_export_core::{Config, Error, Setting, Trust, check};

fn parse(text: &str, trust: Trust) -> Result<Config, Error> {
    Config::parse(&format!("version = 1\n{text}"), trust)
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

#[test]
fn values_come_from_the_file_then_the_defaults() {
    let text = "[plugins.pdf.options]\npaper = 'a5'\n[plugins.mermaid.options.config]\nflowchart = { 'a b' = 1.5 }\npie = {}";
    let config = parse(text, Trust::BuiltIn).unwrap();
    let show = |is_default| -> Vec<_> {
        let settings = config.settings().into_iter();
        let settings = settings.filter(|setting| setting.is_default == is_default);
        settings
            .map(|setting| format!("{} = {}", setting.key, setting.value))
            .collect()
    };
    assert_eq!(
        show(false),
        [
            r#"plugins.mermaid.options.config.flowchart."a b" = 1.5"#,
            "plugins.mermaid.options.config.pie = {}",
            r#"plugins.pdf.options.paper = "a5""#,
            "version = 1",
        ]
    );
    assert_eq!(
        show(true),
        [
            r#"on_error = "fail""#,
            "plugins.mermaid.enabled = true",
            "plugins.mermaid.options.shadows = false",
            r#"plugins.mermaid.options.theme = "default""#,
            r#"plugins.mermaid.timeout = "60s""#,
            "plugins.pdf.enabled = true",
            r#"plugins.pdf.options.code_theme = "light""#,
            r#"plugins.pdf.options.font = "Libertinus Serif""#,
            r#"plugins.pdf.options.font_size = "11pt""#,
            r#"plugins.pdf.options.margin = "20mm""#,
            "plugins.pdf.options.page_numbers = true",
            r#"transforms = ["mermaid"]"#,
        ]
    );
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
        (
            "plugins.mermaid.options.config.pie.textPosition = [inf]",
            "plugins.mermaid.options.config.pie.textPosition: inf is not",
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
    ] {
        let error = Config::parse(text, Trust::External).unwrap_err();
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
    let error = error(&format!(
        "plugins.mermaid.options.config.{} = 1",
        "a".repeat(60_000)
    ));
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
fn unusual_keys_are_still_toml() {
    let text = r#"plugins.mermaid.options.config."a\u007f\"b\n" = 1"#;
    let settings = parse(text, Trust::BuiltIn).unwrap().settings();
    let lines = settings
        .iter()
        .map(|setting| format!("{} = {}\n", setting.key, setting.value));
    let again = Config::parse(&lines.collect::<String>(), Trust::BuiltIn).unwrap();
    let keys = |settings: Vec<Setting>| -> Vec<_> {
        settings.into_iter().map(|setting| setting.key).collect()
    };
    assert_eq!(keys(again.settings()), keys(settings));
}
