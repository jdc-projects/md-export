//! Leaves control characters out of what a document says: HTML and Word allow none, and no font has them.

use md_export_contract::{Data, Kind, Node};
use percent_encoding::{CONTROLS, percent_decode_str, utf8_percent_encode};

use crate::{Document, parts::UNSAFE};

/// The same without them.
pub(crate) fn cleaned(mut document: Document) -> Document {
    clean(&mut document.root);
    let metadata = &mut document.metadata;
    let titles = metadata.title.iter_mut().chain(&mut metadata.subtitle);
    clean_all(titles.chain(&mut metadata.authors));
    document
}

pub(crate) fn clean(node: &mut Node) {
    match &mut node.kind {
        Kind::Text { value }
        | Kind::InlineCode { value }
        | Kind::Math { value }
        | Kind::InlineMath { value }
        | Kind::Html { value } => clean_text(value),
        Kind::Code { lang, meta, value } => {
            clean_all([lang, meta].into_iter().flatten());
            clean_text(value);
        }
        Kind::Link { url, title, .. } => {
            clean_address(url);
            clean_all(title);
        }
        Kind::Image { title, alt, .. } => clean_all([title, alt].into_iter().flatten()),
        Kind::ContainerDirective { attributes, .. } => clean_all(&mut attributes.title),
        _ => {}
    }
    if let Some(data) = &mut node.data {
        clean_data(data);
    }
    for child in node.children_mut().into_iter().flatten() {
        clean(child);
    }
}

fn clean_data(data: &mut Data) {
    clean_all([&mut data.number, &mut data.marker].into_iter().flatten());
    clean_all(data.names.iter_mut().chain(&mut data.end_names));
    let pieces = data.lines.iter_mut().flatten().flatten();
    clean_all(pieces.map(|piece| &mut piece.text));
}

pub(crate) fn clean_all<'a>(texts: impl IntoIterator<Item = &'a mut String>) {
    texts.into_iter().for_each(clean_text);
}

/// Those that are spaces, such as a form feed, become one, so that words stay apart.
fn clean_text(text: &mut String) {
    if !text.contains(is_wrong) {
        return;
    }
    let whole = text.replace("\r\n", "\n");
    let kept = whole.chars().filter_map(|c| match c {
        c if !is_wrong(c) => Some(c),
        c if c.is_whitespace() => Some(' '),
        _ => None,
    });
    *text = kept.collect();
}

/// In an address they are part of it, so they stay, as browsers write them, but for what those leave out. What is before its
/// colon is read without them, and so is the name of a place in a document, as the place itself has none.
fn clean_address(url: &mut String) {
    let (address, place) = url.split_at(url.find('#').unwrap_or(url.len()));
    let colon = address.find([':', '/', '?']);
    let colon = colon.filter(|at| address[*at..].starts_with(':'));
    let mut name = percent_decode_str(place).decode_utf8_lossy().into_owned();
    let has_own_place = colon.is_none() && name.contains(is_wrong);
    if !url.contains(is_wrong) && !has_own_place {
        return;
    }
    let (scheme, path) = address.split_at(colon.unwrap_or_default());
    let scheme = scheme.replace(is_wrong, "");
    let place = if has_own_place {
        clean_text(&mut name);
        format!("#{}", utf8_percent_encode(&name[1..], UNSAFE))
    } else {
        encoded(place)
    };
    *url = format!("{scheme}{}{place}", encoded(path));
}

fn encoded(part: &str) -> String {
    let part = part.replace('\r', "");
    let parts = part.split_inclusive(is_wrong).map(|part| {
        let end = part.chars().next_back().filter(|c| is_wrong(*c));
        let (start, end) = part.split_at(part.len() - end.map_or(0, char::len_utf8));
        format!("{start}{}", utf8_percent_encode(end, CONTROLS))
    });
    parts.collect()
}

/// The last two are no characters, which XML does not allow either.
fn is_wrong(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\n') || matches!(c, '\u{fffe}' | '\u{ffff}')
}
