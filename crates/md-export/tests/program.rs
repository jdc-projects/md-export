//! With a test here, `cargo test` builds the program too. The mutation tests need that, as those of `md-export-tests` run it.

use std::{io, process::Command};

#[test]
fn it_says_its_version() -> io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_md-export"))
        .arg("--version")
        .output()?;
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        said.trim(),
        concat!("md-export ", env!("CARGO_PKG_VERSION"))
    );
    Ok(())
}
