mod image;
mod pages;

use std::{
    env,
    error::Error,
    fs, io,
    path::Path,
    process::{Command, Output},
};

use sha2::{Digest, Sha256};

pub use image::Image;
pub use pages::Pages;

/// Those that come with md-export.
pub const DESIGNS: [&str; 7] = [
    "plain",
    "modern",
    "bold",
    "formal",
    "compact",
    "swiss",
    "datasheet",
];

/// All there is to know of a program that did something else than it should.
#[must_use]
pub fn described(output: &Output) -> String {
    let [stdout, stderr] =
        [&output.stdout, &output.stderr].map(|text| String::from_utf8_lossy(text));
    format!("{}\nstdout: {stdout}\nstderr: {stderr}", output.status)
}

/// Runs md-export in `folder`, which also has the settings of the user: none, unless a test puts some there.
///
/// # Errors
///
/// If it cannot start.
pub fn run(folder: &Path, args: &[&str]) -> Result<Output, Box<dyn Error>> {
    let program =
        env::var_os("MD_EXPORT_BIN").ok_or("MD_EXPORT_BIN is not set: use `mise run test`")?;
    Ok(Command::new(program)
        .args(args)
        .current_dir(folder)
        .env("XDG_CONFIG_HOME", folder)
        .env("APPDATA", folder)
        .env_remove("MD_EXPORT_CONFIG")
        .output()?)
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

/// The SHA-256 of `data`, as files of checksums write it.
pub fn checksum(data: impl AsRef<[u8]>) -> String {
    let digest = Sha256::digest(data);
    let (halves, _) = digest.as_chunks();
    let halves = halves
        .iter()
        .map(|half| format!("{:032x}", u128::from_be_bytes(*half)));
    halves.collect::<Vec<_>>().concat()
}
