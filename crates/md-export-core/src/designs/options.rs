//! The options of plugins that a design can set.

use md_export_contract::{Design, FromDesign};
use serde_json::Value;

/// What an option can take from a design, if that has it.
pub(crate) fn option(design: &Design, from: FromDesign) -> Option<Value> {
    let length = |points: f64| format!("{}pt", (points * 1000.0).round() / 1000.0);
    let text = match from {
        FromDesign::BodyFont => design.body_font.clone(),
        FromDesign::HeadingFont => design.heading_font.clone(),
        FromDesign::CodeFont => design.code_font.clone(),
        FromDesign::Size => design.body.as_ref()?.size.map(length),
        FromDesign::Paper => design.page.as_ref()?.paper.clone(),
        FromDesign::Margin => design.page.as_ref()?.margin.map(length),
    };
    text.map(Value::from)
}

/// What a `design.yaml` calls it.
pub(crate) fn setting(from: FromDesign) -> &'static str {
    match from {
        FromDesign::BodyFont => "body_font",
        FromDesign::HeadingFont => "heading_font",
        FromDesign::CodeFont => "code_font",
        FromDesign::Size => "body.size",
        FromDesign::Paper => "page.paper",
        FromDesign::Margin => "page.margin",
    }
}

/// Whether it says anything of `setting`, such as `heading_font`.
pub(crate) fn has(design: &Design, setting: &str) -> bool {
    let design = serde_json::to_value(design).unwrap_or_default();
    design.get(setting).is_some_and(|value| !value.is_null())
}
