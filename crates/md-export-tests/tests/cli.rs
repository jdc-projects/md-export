use std::{env, error::Error, fs, path::Path, process::Command};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    args: Vec<String>,
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    code: i32,
    stdout: Vec<String>,
    stderr: Vec<String>,
}

fn run(path: &Path) -> datatest_stable::Result<()> {
    let case: Case = toml::from_str(&fs::read_to_string(path)?)?;
    let binary =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    let output = Command::new(binary)
        .args(&case.args)
        .current_dir(path.parent().ok_or("a case needs a directory")?)
        .output()?;

    let stdout = String::from_utf8(output.stdout)?;
    let stderr = String::from_utf8(output.stderr)?;
    if output.status.code() != Some(case.expect.code) {
        return Err(format!("{}, not {}\n{stderr}", output.status, case.expect.code).into());
    }
    check("stdout", &stdout, &case.expect.stdout)?;
    check("stderr", &stderr, &case.expect.stderr)
}

fn check(name: &str, actual: &str, expected: &[String]) -> Result<(), Box<dyn Error>> {
    if expected.is_empty() && !actual.is_empty() {
        return Err(format!("{name} should be empty:\n{actual}").into());
    }
    match expected.iter().find(|text| !actual.contains(*text)) {
        Some(missing) => Err(format!("{name} lacks {missing:?}:\n{actual}").into()),
        None => Ok(()),
    }
}

datatest_stable::harness! {
    { test = run, root = "cases/cli", pattern = r"case\.toml$" },
}
