//! What our renderers share: their messages, and where links lead.

mod links;

use std::{
    collections::HashMap,
    io::{self, BufRead, BufWriter, Write},
    panic,
    process::ExitCode,
    thread,
};

use icu_locale::{Locale, LocaleCanonicalizer, LocaleDirectionality, subtags::script};
use md_export_contract::{
    CONTRACT, Drawn, Inline, Node, Page, Problem, RenderRequest, RenderResponse,
};
use serde_json::Number;

pub use links::{Places, collect_text, title_of};

/// Whether text in `language` runs from right to left, by its script, or else by the one that is usual for it, such as
/// Arabic for `pa-PK`.
#[must_use]
pub fn is_right_to_left(language: &str) -> bool {
    // Of one with a mistake after it, or of an older form such as `ar-arb`, the language alone.
    let first = language.split('-').next().unwrap_or_default();
    let known = Locale::try_from_str(language).or_else(|_| Locale::try_from_str(first));
    let Ok(mut locale) = known else {
        return false;
    };
    LocaleCanonicalizer::new_common().canonicalize(&mut locale);
    // How Urdu and some others write `Arab`, which the library does not know.
    if locale.id.script == Some(script!("Aran")) {
        locale.id.script = Some(script!("Arab"));
    }
    LocaleDirectionality::new_extended().is_right_to_left(&locale.id)
}

const STACK: usize = 32 << 20;

/// Draws a document, or says why it cannot. Any warnings go in the list. It may take what it needs out of the request.
pub type Render = fn(&mut RenderRequest, &mut Vec<Problem>) -> Result<Drawn, Problem>;

/// Reads render requests from stdin, each a line, and writes an answer to each to `out`, until there are no more.
///
/// # Errors
///
/// If the request cannot be read, or the answer written.
pub fn answer(render: Render, out: impl Write) -> io::Result<ExitCode> {
    // In one line, as the core shows it.
    panic::set_hook(Box::new(|panic| {
        let message = panic.payload_as_str().unwrap_or("unknown cause");
        eprintln!("crashed: {message}");
    }));
    let mut out = BufWriter::new(out);
    for line in io::stdin().lock().lines() {
        let line = line?;
        let request = serde_json::from_str(&line)?;
        drop(line); // as it can have large pictures
        let Some(response) = respond(render, request)? else {
            return Ok(ExitCode::FAILURE);
        };
        serde_json::to_writer(&mut out, &response)?;
        out.write_all(b"\n")?;
        out.flush()?;
    }
    Ok(ExitCode::SUCCESS)
}

/// Nothing, if it crashed.
fn respond(render: Render, mut request: RenderRequest) -> io::Result<Option<RenderResponse>> {
    let work = move || {
        let mut warnings = vec![];
        let mut response = RenderResponse {
            contract: CONTRACT,
            ..RenderResponse::default()
        };
        match render(&mut request, &mut warnings) {
            Ok(Drawn::File(output)) => response.output = output,
            Ok(Drawn::Pages(pages)) => response.pages = pages.into_iter().map(Page).collect(),
            Err(error) => response.errors.push(error),
        }
        response.warnings = warnings;
        response
    };
    Ok(thread::Builder::new()
        .stack_size(STACK)
        .spawn(work)?
        .join()
        .ok())
}

#[must_use]
pub fn problem(message: impl Into<String>) -> Problem {
    Problem {
        message: message.into(),
        ..Problem::default()
    }
}

#[must_use]
pub fn wrong(option: &str, message: impl Into<String>) -> Problem {
    Problem {
        option: Some(option.into()),
        ..problem(message)
    }
}

/// A problem with a node, where the document has it.
#[must_use]
pub fn problem_at(node: &Node, message: impl Into<String>) -> Problem {
    Problem {
        line: node.position.map(|position| position.start.line),
        file: node.file().map(Into::into),
        ..problem(message)
    }
}

/// The option of how many levels of headings to list.
///
/// # Errors
///
/// If there are no such levels.
pub fn contents_depth(depth: &Number) -> Result<u64, Problem> {
    let depth = depth.as_u64().filter(|depth| (1..=6).contains(depth));
    depth.ok_or_else(|| wrong("contents_depth", "must be from 1 to 6"))
}

/// The option of a light or dark look.
///
/// # Errors
///
/// If it is anything else.
pub fn is_dark(option: &str, value: &str) -> Result<bool, Problem> {
    match value {
        "light" => Ok(false),
        "dark" => Ok(true),
        _ => Err(wrong(option, "must be \"light\" or \"dark\"")),
    }
}

/// The images that belong in a line of text, by the address that nodes use.
#[must_use]
pub fn inline_images(request: &RenderRequest) -> HashMap<String, Inline> {
    let assets = request.assets.iter();
    assets
        .filter_map(|(name, asset)| Some((format!("asset:{name}"), asset.inline?)))
        .collect()
}
