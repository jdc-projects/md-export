use std::process::Output;

/// All there is to know of a program that did something else than it should.
#[must_use]
pub fn described(output: &Output) -> String {
    let [stdout, stderr] =
        [&output.stdout, &output.stderr].map(|text| String::from_utf8_lossy(text));
    format!("{}\nstdout: {stdout}\nstderr: {stderr}", output.status)
}
