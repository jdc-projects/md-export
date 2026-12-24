//! Reads a render request from stdin, and writes the answer to stdout.

mod pdf;

use std::{
    any::Any,
    fs::OpenOptions,
    io::{self, Read, Write},
    panic, thread,
};

use filedescriptor::{FileDescriptor, StdioDescriptor};
use md_export_contract::{Problem, RenderRequest, RenderResponse};

const STACK: usize = 32 << 20;

fn main() -> io::Result<()> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    let request: RenderRequest = serde_json::from_str(&text)?;
    drop(text);
    // Typst's SVG library prints for some emoji.
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let nowhere = OpenOptions::new().write(true).open(nowhere)?;
    let stdout = FileDescriptor::redirect_stdio(&nowhere, StdioDescriptor::Stdout)
        .map_err(io::Error::other)?;
    let work = move || {
        let mut warnings = vec![];
        // Its message is in the answer.
        panic::set_hook(Box::new(|_| {}));
        let result = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            pdf::render(&request, &mut warnings)
        }));
        let result = result.unwrap_or_else(|panic| Err(crash(&*panic)));
        match result {
            Ok(output) => RenderResponse {
                output,
                errors: vec![],
                warnings,
            },
            Err(error) => RenderResponse {
                output: vec![],
                errors: vec![error],
                warnings,
            },
        }
    };
    let response = thread::Builder::new().stack_size(STACK).spawn(work)?.join();
    let response = response.map_err(|_| io::Error::other("crashed"))?;
    let mut stdout = stdout.as_file().map_err(io::Error::other)?;
    stdout.write_all(&serde_json::to_vec(&response)?)
}

fn crash(panic: &(dyn Any + Send)) -> Problem {
    let message = panic.downcast_ref::<String>().map(String::as_str);
    let message = message.or(panic.downcast_ref::<&str>().copied());
    Problem {
        message: format!("crashed: {}", message.unwrap_or("unknown cause")),
        ..Problem::default()
    }
}
