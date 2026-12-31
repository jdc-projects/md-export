//! Measures and places the text of drawings, for plugins that Bun runs.
#![expect(
    clippy::needless_pass_by_value,
    reason = "JavaScript gives its own copies"
)]

use md_export_text::{
    fonts::{self, Style},
    labels,
};
use napi_derive::napi;

/// In ems.
#[napi]
#[must_use]
pub fn width(text: String, family: String, mono: bool, bold: bool, italic: bool) -> f64 {
    let main = labels::main_font(mono || labels::is_mono(&family));
    fonts::width(&text, main, Style { bold, italic })
}

#[napi(object)]
pub struct Labelled {
    pub svg: String,
    pub alt: String,
}

/// # Errors
/// If the SVG cannot be read.
#[napi]
pub fn label(svg: String) -> napi::Result<Labelled> {
    let labelled = labels::label(&svg).map_err(napi::Error::from_reason)?;
    let svg =
        String::from_utf8(labelled.svg).map_err(|e| napi::Error::from_reason(e.to_string()))?;
    Ok(Labelled {
        svg,
        alt: labelled.alt,
    })
}
