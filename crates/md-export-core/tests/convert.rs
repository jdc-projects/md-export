use jiff::Timestamp;
use md_export_core::{Config, Directory, Error, Format, SettingsFormat, Trust, convert};

const BROKEN: &str = "```mermaid\nflowchart LR\n a -->\n```\n\n```mermaid\npie\n \"a\": 1\n```\n";

fn run(config: &Config) -> Result<Vec<String>, Error> {
    let folder = tempfile::tempdir().unwrap();
    let files = Directory::new(folder.path(), folder.path()).unwrap();
    let output = convert(BROKEN, Format::Pdf, Timestamp::UNIX_EPOCH, &files, config)?;
    Ok(output.warnings.iter().map(ToString::to_string).collect())
}

#[test]
fn a_broken_diagram_stops_the_conversion_unless_told_otherwise() {
    let error = "line 3: mermaid: Expected a node id, got the end of the text.";
    assert_eq!(run(&Config::default()).unwrap_err().to_string(), error);
    let warning = error.replace("mermaid: ", "mermaid: left as it was: ");
    let config = Config::parse(
        "version = 1\non_error = 'warn'",
        SettingsFormat::Toml,
        Trust::BuiltIn,
    )
    .unwrap();
    assert_eq!(run(&config).unwrap(), [warning]);
}
