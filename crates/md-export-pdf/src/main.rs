//! Reads a render request from stdin, and writes the answer to stdout.

mod pdf;

use std::{
    fs::OpenOptions,
    io::{self, Read, Write},
    panic,
    process::ExitCode,
    thread,
};

use filedescriptor::{FileDescriptor, StdioDescriptor};
use md_export_contract::{CONTRACT, RenderRequest, RenderResponse};

const STACK: usize = 32 << 20;

fn main() -> io::Result<ExitCode> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    let request: RenderRequest = serde_json::from_str(&text)?;
    drop(text);
    // Typst's SVG library prints for some emoji.
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let nowhere = OpenOptions::new().write(true).open(nowhere)?;
    let stdout = FileDescriptor::redirect_stdio(&nowhere, StdioDescriptor::Stdout)
        .map_err(io::Error::other)?;
    // In one line, as the core shows it.
    panic::set_hook(Box::new(|panic| {
        let message = panic.payload_as_str().unwrap_or("unknown cause");
        eprintln!("crashed: {message}");
    }));
    let work = move || {
        let mut warnings = vec![];
        let (output, errors) = match pdf::render(&request, &mut warnings) {
            Ok(output) => (output, vec![]),
            Err(error) => (vec![], vec![error]),
        };
        RenderResponse {
            contract: CONTRACT,
            output,
            errors,
            warnings,
        }
    };
    let Ok(response) = thread::Builder::new().stack_size(STACK).spawn(work)?.join() else {
        return Ok(ExitCode::FAILURE);
    };
    let mut stdout = stdout.as_file().map_err(io::Error::other)?;
    stdout.write_all(&serde_json::to_vec(&response)?)?;
    Ok(ExitCode::SUCCESS)
}
