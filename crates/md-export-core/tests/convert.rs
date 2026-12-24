use jiff::Timestamp;
use md_export_core::{Directory, Error, Format, OnError, Settings, convert};

const BROKEN: &str = "```mermaid\nflowchart LR\n a -->\n```\n\n```mermaid\npie\n \"a\": 1\n```\n";

fn run(on_error: OnError) -> Result<Vec<String>, Error> {
    let folder = tempfile::tempdir().unwrap();
    let files = Directory::new(folder.path(), folder.path()).unwrap();
    let settings = Settings { on_error };
    let output = convert(BROKEN, Format::Pdf, Timestamp::UNIX_EPOCH, &files, settings)?;
    Ok(output.warnings.iter().map(ToString::to_string).collect())
}

#[test]
fn a_broken_diagram_stops_the_conversion_unless_told_otherwise() {
    let error = "line 3: mermaid: Expected a node id, got the end of the text.";
    assert_eq!(run(OnError::Fail).unwrap_err().to_string(), error);
    let warning = error.replace("mermaid: ", "mermaid: left as it was: ");
    assert_eq!(run(OnError::Warn).unwrap(), [warning]);
}
