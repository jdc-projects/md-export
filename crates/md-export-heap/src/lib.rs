//! Records what a program of ours keeps in memory. No release has it: see `docs/specs/testing/performance.md`.

use std::{env, path::PathBuf, process};

use heapscope::{Alloc, Output, Profiler, StartError};

#[global_allocator]
static ALLOCATOR: Alloc = Alloc::system();

/// More than that of most calls in Typst, which lays out blocks in blocks.
const DEPTH: usize = 64;

/// Records until the result is dropped, then writes `<program>-<process>` as `.json` and `.html` into the folder
/// `$MD_EXPORT_HEAP`. Without that, it does nothing.
///
/// # Errors
///
/// If it cannot record, such as in a build without frame pointers.
pub fn record(program: &str) -> Result<Option<Profiler>, StartError> {
    let Some(folder) = env::var_os("MD_EXPORT_HEAP") else {
        return Ok(None);
    };
    let path = PathBuf::from(folder).join(format!("{program}-{}", process::id()));
    Profiler::builder()
        .max_depth(DEPTH)
        .output(Output::native(path.with_added_extension("json")))
        .also(Output::html(path.with_added_extension("html")))
        .build()
        .map(Some)
}
