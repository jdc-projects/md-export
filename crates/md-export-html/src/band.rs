//! The header and footer of a design, which are there once, as a page on a screen has no others.

use std::{collections::HashMap, fmt::Write};

use md_export_contract::{Band, Piece, Weight};

use crate::{design::line, look::colour, write::escape};

/// The element, before or after what is in the document. Nothing if there is nothing in it.
pub(crate) fn draw(band: &Band, tag: &str, pictures: &HashMap<String, String>) -> String {
    let slots = [&band.left, &band.middle, &band.right];
    if slots.iter().all(|slot| slot.is_empty()) {
        return String::new();
    }
    let mut html = format!("<{tag} class=\"band\">");
    for slot in slots {
        html.push_str("<span>");
        for piece in slot {
            let _ = match piece {
                Piece::Text { text } => write!(html, "{}", escape(text)),
                // It has none.
                Piece::Page { .. } => Ok(()),
                Piece::Image { image } => write!(
                    html,
                    "<img {} alt=\"{}\" style=\"height:{}pt\"/>",
                    pictures.get(&image.url).map_or("", String::as_str),
                    escape(&image.alt),
                    image.height
                ),
            };
        }
        html.push_str("</span>");
    }
    let _ = writeln!(html, "</{tag}>");
    html
}

/// The rules for both.
pub(crate) fn rules(header: Option<&Band>, footer: Option<&Band>) -> String {
    let mut css = String::new();
    for (band, tag, side, inner) in [
        (header, "header", "top", "bottom"),
        (footer, "footer", "bottom", "top"),
    ] {
        let Some(band) = band else { continue };
        if let Some(bar) = &band.bar {
            let _ = writeln!(css, "body{{border-{side}:{}}}", line(bar, "var(--text)"));
        }
        let ink = band.colour.as_ref().map_or("var(--quiet)".into(), colour);
        let weight = if band.weight == Some(Weight::Bold) {
            "bold"
        } else {
            "normal"
        };
        let own = band.line.as_ref().map(|own| {
            format!(
                ";padding-{inner}:0.4em;border-{inner}:{}",
                line(own, "var(--line)")
            )
        });
        let _ = writeln!(
            css,
            "{tag}.band{{font-size:{}em;color:{ink};font-weight:{weight}{}}}",
            band.size,
            own.unwrap_or_default()
        );
    }
    css
}
