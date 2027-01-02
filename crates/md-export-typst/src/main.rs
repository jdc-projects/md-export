//! Reads a render request from stdin, and writes the answer to stdout.

mod code;
mod fonts;
mod image;
mod links;
mod marks;
mod notes;
mod options;
mod page;
mod pixels;
mod sources;
#[cfg(feature = "profile")]
mod times;
mod ways;
mod word;
mod words;

use std::{fs::OpenOptions, io, process::ExitCode};

use filedescriptor::{FileDescriptor, StdioDescriptor};

fn main() -> io::Result<ExitCode> {
    #[cfg(feature = "profile")]
    let _heap = md_export_heap::record("md-export-typst").map_err(io::Error::other)?;
    // Typst's SVG library prints for some emoji.
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let nowhere = OpenOptions::new().write(true).open(nowhere)?;
    let stdout = FileDescriptor::redirect_stdio(&nowhere, StdioDescriptor::Stdout)
        .map_err(io::Error::other)?;
    let stdout = stdout.as_file().map_err(io::Error::other)?;
    let render: md_export_render::Render = |request, warnings| {
        let drawn = page::render(request, warnings);
        // Typst keeps what it worked out. This leaves what the last two documents used, as the next may be much like them.
        typst::comemo::evict(1);
        drawn
    };
    md_export_render::answer(render, stdout)
}
