//! Reads a render request from stdin, and writes the answer to stdout.

mod code;
mod notes;
mod options;
mod page;
mod picture;
mod write;

use std::{io, process::ExitCode};

fn main() -> io::Result<ExitCode> {
    md_export_render::answer(page::render, io::stdout())
}
