//! Reads a render request from stdin, and writes the answer to stdout.

mod band;
mod code;
mod design;
mod fonts;
mod look;
mod notes;
mod options;
mod page;
mod picture;
mod subset;
mod write;

use std::{io, process::ExitCode};

fn main() -> io::Result<ExitCode> {
    #[cfg(feature = "profile")]
    let _heap = md_export_heap::record("md-export-html").map_err(io::Error::other)?;
    md_export_render::answer(
        |request, warnings| page::render(request, warnings),
        io::stdout(),
    )
}
