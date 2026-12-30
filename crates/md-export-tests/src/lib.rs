mod image;
mod pages;

use std::{fs, io, path::Path, process::Output};

pub use image::Image;
pub use pages::Pages;

/// All there is to know of a program that did something else than it should.
#[must_use]
pub fn described(output: &Output) -> String {
    let [stdout, stderr] =
        [&output.stdout, &output.stderr].map(|text| String::from_utf8_lossy(text));
    format!("{}\nstdout: {stdout}\nstderr: {stderr}", output.status)
}

/// Puts the program at `to`, as a link where that is safe: Linux may refuse to start a file that was only just written.
///
/// # Errors
///
/// If it can do neither.
pub fn place_program(program: &Path, to: &Path) -> io::Result<()> {
    // While it checks the signature of a program, macOS kills it if a link to its file comes or goes, as other tests' do.
    if cfg!(target_os = "macos") || fs::hard_link(program, to).is_err() {
        fs::copy(program, to)?;
    }
    Ok(())
}
