//! Lays a design over the one that it extends.

use std::path::Path;

use serde_json::{Value, json};

use super::look::Drawn;
use crate::{
    colours::usual,
    config::{Table, put_over},
    files::Listener,
    parts::is_relative,
};

/// The settings that are a colour, or have one for each kind of page.
const COLOURED: [&str; 13] = [
    "primary",
    "secondary",
    "accent",
    "text",
    "charts",
    "quiet",
    "line",
    "soft",
    "colour",
    "fill",
    "stripes",
    "light",
    "dark",
];

/// Puts a design over the one that it extends. Colours that go by another then go by the new one.
pub(super) fn lay(mut lower: Table, upper: Table) -> Table {
    let sets = |name: &str| upper.contains_key(name);
    if sets("primary") && !sets("secondary") {
        lower.shift_remove("secondary");
    }
    if (sets("primary") || sets("secondary")) && !sets("accent") {
        lower.shift_remove("accent");
    }
    let mut upper = upper;
    let options = ["corners", "align", "table_style"];
    let options = options.map(|option| (option, upper.shift_remove(option)));
    for (option, choice) in options {
        if let Some(choice) = choice.as_ref().and_then(Value::as_str) {
            let has = |name: &str| [&lower, &upper].iter().any(|it| sets_other(it, name));
            let details = details(option, choice, has("line"), has("soft"));
            lower = put_over(without_old(lower, choice), details);
        }
    }
    put_over(lower, upper)
}

/// Gives the file of a logo its whole path, as another design or a config may take it from this one. It must be in `folder`.
pub(super) fn place_logo(settings: &mut Table, folder: &Path, listener: &Listener) -> Drawn<()> {
    let file = match settings.get_mut("logo") {
        Some(Value::Object(logo)) => logo.get_mut("file"),
        // So that another design can change the rest of it.
        Some(logo @ Value::String(_)) => {
            *logo = json!({ "file": logo.take() });
            logo.get_mut("file")
        }
        _ => None,
    };
    let Some(Value::String(file)) = file else {
        return Ok(());
    };
    let here = if folder == Path::new("") {
        Path::new(".")
    } else {
        folder
    };
    // First, as even looking for one on another computer could tell that who is asking.
    if !is_relative(file) {
        return Err(format!("{file}: outside the folder"));
    }
    let missing = |_| format!("{file}: not found");
    let path = here.join(&*file);
    listener.tell(&path);
    let path = path.canonicalize().map_err(missing)?;
    let here = here.canonicalize().map_err(missing)?;
    if !path.starts_with(here) {
        return Err(format!("{file}: outside the folder"));
    }
    let path = path
        .to_str()
        .ok_or_else(|| format!("{file}: a name that is not text"))?;
    *file = path.into();
    Ok(())
}

/// Sets `text`, `quiet` and `line` if the design names them without a colour for them. Not in any other design, so that each
/// format keeps its own.
pub(super) fn with_named_colours(mut settings: Table) -> Table {
    for (name, colour) in usual() {
        let is_set = settings.contains_key(name) || sets_other(&settings, name);
        if is_set || !settings.iter().any(|(key, it)| names(key, it, name)) {
            continue;
        }
        let colour = json!(colour);
        let own = if name == "text" {
            json!({ name: colour })
        } else {
            json!({ "colours": { name: colour } })
        };
        if let Value::Object(own) = own {
            settings = put_over(settings, own);
        }
    }
    settings
}

/// Whether the setting `key` has the colour `name`, or anything in it does.
fn names(key: &str, setting: &Value, name: &str) -> bool {
    match setting {
        Value::String(own) => own == name && COLOURED.contains(&key),
        Value::Array(all) => all.iter().any(|it| names(key, it, name)),
        Value::Object(all) => all.iter().any(|(key, it)| names(key, it, name)),
        _ => false,
    }
}

fn sets_other(settings: &Table, name: &str) -> bool {
    let colours = settings.get("colours");
    colours.is_some_and(|colours| colours.get(name).is_some())
}

/// Takes from a design what tables of another style do not have.
fn without_old(mut design: Table, choice: &str) -> Table {
    let is_table_style = ["minimal", "lines", "striped", "grid"].contains(&choice);
    if is_table_style && let Some(Value::Object(tables)) = design.get_mut("tables") {
        tables.shift_remove("stripes");
        if choice == "minimal"
            && let Some(Value::Object(header)) = tables.get_mut("header")
        {
            header.shift_remove("fill");
        }
    }
    design
}

/// The settings that a choice of an option stands for.
fn details(option: &str, choice: &str, has_line: bool, has_soft: bool) -> Table {
    let line = json!({ "width": "0.75pt", "colour": has_line.then_some("line") });
    let soft = if has_soft {
        json!("soft")
    } else {
        json!({ "light": "#f2f4f6", "dark": "#1b212a" })
    };
    let settings = match (option, choice) {
        ("corners", choice) => {
            let radius = if choice == "round" { "6pt" } else { "0pt" };
            json!({ "boxes": { "radius": radius }, "code": { "radius": radius } })
        }
        ("align", "justified") => json!({ "body": { "align": "justify" } }),
        ("align", _) => json!({ "body": { "align": "start" } }),
        (_, "minimal") => json!({ "tables": { "lines": "none", "header": { "line": line } } }),
        (_, "striped") => {
            json!({ "tables": { "lines": "none", "stripes": soft, "header": { "line": line } } })
        }
        (_, "grid") => json!({ "tables": { "lines": "all", "line": line } }),
        _ => json!({ "tables": { "lines": "rows", "line": line } }),
    };
    match settings {
        Value::Object(settings) => settings,
        _ => Table::new(),
    }
}
