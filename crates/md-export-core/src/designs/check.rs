//! Finds which setting of a design is wrong.

use md_export_contract::{
    BodyLook, BoxesLook, CaptionLook, CodeLook, DESIGN, DesignFile, DesignOption, HeadingLook,
    LeadLook, Length, Levels, Line, LogoPicture, OtherColours, PageLook, QuoteLook, RunningText,
    Shade, Slots, SubtitleLook, TableHeader, TableLook,
};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{
    Error,
    config::{Table, wrong},
    format::join,
};

type Mistake = (Vec<String>, String);

pub(super) fn check_offered(
    changes: &Table,
    offered: &[DesignOption],
    name: &str,
    key: &str,
) -> Result<(), Error> {
    let names: Vec<_> = offered.iter().map(|option| option.name()).collect();
    match changes
        .keys()
        .find(|change| !names.contains(&change.as_str()))
    {
        None => Ok(()),
        Some(change) if names.is_empty() => Err(wrong(
            &join(key, change),
            format!("{name} has nothing to change"),
        )),
        Some(change) => {
            let message = format!(
                "not something to change in {name}, only: {}",
                names.join(", ")
            );
            Err(wrong(&join(key, change), message))
        }
    }
}

pub(super) fn join_all(key: &str, at: &[String]) -> String {
    at.iter().fold(key.to_owned(), |key, name| join(&key, name))
}

/// Checks each setting by itself, to say which is wrong.
pub(super) fn check(settings: &Table) -> Result<(), Mistake> {
    // What reads that says better what is wrong with it.
    for (name, value) in settings.iter().filter(|(name, _)| *name != "extends") {
        if let Value::Object(inside) = value {
            check_section(&[name], inside)?;
        }
        let alone = Table::from_iter([
            ("version".into(), DESIGN.into()),
            (name.clone(), value.clone()),
        ]);
        read_as::<DesignFile>(alone, &[name])?;
    }
    Ok(())
}

fn check_section(at: &[&str], settings: &Table) -> Result<(), Mistake> {
    for (name, value) in settings {
        let inner = [at, &[name]].concat();
        if let Value::Object(inside) = value {
            check_section(&inner, inside)?;
        }
        let alone = Table::from_iter([(name.clone(), value.clone())]);
        match at {
            ["colours"] => read_as::<OtherColours>(alone, &inner)?,
            ["colours", ..] => {} // `light` and `dark`, which are read as one
            ["page"] => read_as::<PageLook<Length>>(alone, &inner)?,
            ["body"] => read_as::<BodyLook<Shade, Length>>(alone, &inner)?,
            ["body", "lead"] => read_as::<LeadLook<Shade>>(alone, &inner)?,
            ["headings"] => read_as::<Levels<Shade, Length>>(alone, &inner)?,
            ["headings", _] => read_as::<HeadingLook<Shade, Length>>(alone, &inner)?,
            ["tables"] => read_as::<TableLook<Shade, Length>>(alone, &inner)?,
            ["tables", "header"] => read_as::<TableHeader<Shade, Length>>(alone, &inner)?,
            ["boxes"] => read_as::<BoxesLook<Shade, Length>>(alone, &inner)?,
            ["quotes"] => read_as::<QuoteLook<Shade, Length>>(alone, &inner)?,
            ["logo"] => read_as::<LogoPicture>(alone, &inner)?,
            ["header" | "footer"] => read_as::<RunningText>(alone, &inner)?,
            ["above_title"] => read_as::<Slots>(alone, &inner)?,
            ["code"] => read_as::<CodeLook<Shade, Length>>(alone, &inner)?,
            ["subtitle"] => read_as::<SubtitleLook<Shade>>(alone, &inner)?,
            ["captions"] => read_as::<CaptionLook<Shade>>(alone, &inner)?,
            [.., "line" | "bar" | "border" | "line_above" | "line_below"] => {
                read_as::<Line<Shade, Length>>(alone, &inner)?;
            }
            _ => {} // what is around it is wrong too, or a colour
        }
    }
    Ok(())
}

fn read_as<T: DeserializeOwned>(settings: Table, at: &[&str]) -> Result<(), Mistake> {
    let read = serde_json::from_value::<T>(settings.into());
    read.map(drop).map_err(|error| {
        let at = at.iter().map(|name| (*name).to_owned()).collect();
        // A choice has no more to it than its name.
        let message = error.to_string();
        let message = message.replace(
            "expected string or map",
            "expected one of its choices, as text",
        );
        let message = message.replace("expected f64", "expected a number");
        let message = match message.split_once("expected struct ") {
            Some((found, _)) => format!("{found}expected a table of settings"),
            None => message,
        };
        // The key says which.
        let known = message
            .strip_prefix("unknown field `")
            .and_then(|rest| rest.split_once("`, "));
        (
            at,
            known.map_or(message.clone(), |(_, known)| format!("unknown, {known}")),
        )
    })
}
