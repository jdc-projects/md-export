//! Lays a design over the one that it extends.

use std::path::Path;

use serde_json::{Value, json};

use super::look::Drawn;
use crate::{
    config::{Table, put_over},
    files::Listener,
    parts::is_relative,
};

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
            let has_soft = [&lower, &upper].iter().any(|it| has_soft(it));
            lower = put_over(
                without_old(lower, choice),
                details(option, choice, has_soft),
            );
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

fn has_soft(settings: &Table) -> bool {
    let colours = settings.get("colours");
    colours.is_some_and(|colours| colours.get("soft").is_some())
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
fn details(option: &str, choice: &str, has_soft: bool) -> Table {
    let line = json!({ "width": "0.75pt", "colour": "line" });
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
