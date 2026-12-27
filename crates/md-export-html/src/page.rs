use std::{collections::HashMap, fmt::Write, ptr};

use md_export_contract::{Drawn, Kind, Node, Problem, RenderRequest};
use md_export_render::{Places, collect_text, inline_images};

use crate::{
    code, fonts,
    notes::Notes,
    options::Options,
    picture,
    write::{Writer, escape, link_to},
};

const STYLE: &str = include_str!("page.css");
const DARK: &str = include_str!("dark.css");
/// Nothing runs, and nothing loads, even if the rest of the file could be made to try.
const POLICY: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";
/// What a page with a font of its own also needs.
const FONT_POLICY: &str = "; font-src data:";
const RIGHT_TO_LEFT: [&str; 10] = ["ar", "dv", "fa", "he", "ks", "ps", "sd", "ug", "ur", "yi"];

/// Draws the document as one HTML file, which holds all that it needs.
pub(crate) fn render(
    request: &RenderRequest,
    warnings: &mut Vec<Problem>,
) -> Result<Drawn, Problem> {
    let mut options = Options::read(&request.options)?;
    let document = &request.document;
    let inline = inline_images(request);
    let notes = Notes::of(document);
    let mut places = Places::new(inline.clone());
    let mut ids = Ids::default();
    name_all(document, &mut places, &mut ids);
    let mut listed = vec![];
    draw_all(document, &mut ids, &mut places, &mut listed);
    for (_, note) in &notes.drawn {
        for child in note.children() {
            draw_all(child, &mut ids, &mut places, &mut vec![]);
        }
    }
    let pictures = request.assets.iter();
    let pictures = pictures
        .map(|(name, asset)| (format!("asset:{name}"), picture::attributes(asset)))
        .collect();

    let mut writer = Writer::new(&places, &ids, &notes, &pictures);
    let title = request.metadata.title.as_deref();
    let title = title.filter(|title| !title.trim().is_empty());
    let page_title = title_of(title, &listed, &inline);
    let is_combined = !request.parts.is_empty();
    let contents = if is_combined || options.contents {
        listed.retain(|(depth, _)| u64::from(*depth) <= options.contents_depth);
        contents(&listed, &ids, &mut writer)
    } else {
        String::new()
    };
    parts(document, &request.parts, &mut writer);
    writer.all_notes();
    let body = writer.take();
    warnings.append(&mut writer.warnings);
    warnings.sort_by_key(|problem| problem.line);

    let mut shown = String::from("<body>\n<main>\n");
    if let Some(title) = title.filter(|_| is_combined) {
        let _ = writeln!(shown, "<p class=\"title\">{}</p>", escape(title));
    }
    shown.push_str(&contents);
    shown.push_str(&body);
    shown.push_str("</main>\n</body>\n");
    let font = fonts::embed(options.font.trim_matches('"'), &request.fonts, &shown)?;
    if font.is_some() {
        options.font = format!("\"{}\"", fonts::NAME);
    }
    let mut html = head(request, &options, &page_title, font.as_deref());
    html.push_str(&shown);
    html.push_str("</html>\n");
    Ok(Drawn::File(html.into_bytes()))
}

/// What links can lead to, by the node.
#[derive(Default)]
pub(crate) struct Ids {
    /// The IDs of what each node starts. A heading has its own first.
    pub(crate) starts: HashMap<*const Node, Vec<String>>,
    /// Those of what is after its last line.
    pub(crate) ends: HashMap<*const Node, Vec<String>>,
}

fn name_all(node: &Node, places: &mut Places, ids: &mut Ids) {
    if let Kind::Heading { .. } = node.kind {
        ids.starts
            .insert(ptr::from_ref(node), vec![places.name(node)]);
    }
    for child in node.children() {
        name_all(child, places, ids);
    }
}

/// Gives IDs to all outside the definitions of footnotes, which may never be drawn, and lists the headings.
fn draw_all<'a>(
    node: &'a Node,
    ids: &mut Ids,
    places: &mut Places,
    listed: &mut Vec<(u8, &'a Node)>,
) {
    match node.kind {
        Kind::FootnoteDefinition { .. } => return,
        Kind::Heading { depth, .. } => {
            for id in ids
                .starts
                .get_mut(&ptr::from_ref(node))
                .into_iter()
                .flatten()
            {
                *id = places.add_heading(id);
            }
            listed.push((depth, node));
        }
        _ => {}
    }
    for (names, ids) in [
        (node.names(), &mut ids.starts),
        (node.end_names(), &mut ids.ends),
    ] {
        let new: Vec<_> = names.iter().filter_map(|name| places.add(name)).collect();
        if !new.is_empty() {
            ids.entry(ptr::from_ref(node)).or_default().extend(new);
        }
    }
    for child in node.children() {
        draw_all(child, ids, places, listed);
    }
}

/// A page must have a title.
fn title_of(
    title: Option<&str>,
    headings: &[(u8, &Node)],
    inline: &HashMap<String, md_export_contract::Inline>,
) -> String {
    let first = || {
        let mut texts = vec![];
        collect_text(headings.first()?.1, inline, &mut texts);
        Some(texts.concat()).filter(|text| !text.trim().is_empty())
    };
    title
        .map(Into::into)
        .or_else(first)
        .unwrap_or_else(|| "Document".into())
}

/// `font` holds the rules for one that the page brings.
fn head(request: &RenderRequest, options: &Options, title: &str, font: Option<&str>) -> String {
    let lang = request.metadata.lang.as_deref().unwrap_or("en");
    let language = lang.split('-').next().unwrap_or_default().to_lowercase();
    let direction = if RIGHT_TO_LEFT.contains(&language.as_str()) {
        " dir=\"rtl\""
    } else {
        ""
    };
    let mut html = format!(
        "<!DOCTYPE html>\n<html lang=\"{}\"{direction}>\n",
        escape(lang)
    );
    html.push_str("<head>\n<meta charset=\"utf-8\"/>\n");
    let more = font.map_or("", |_| FONT_POLICY);
    let _ = writeln!(
        html,
        "<meta http-equiv=\"Content-Security-Policy\" content=\"{POLICY}{more}\"/>"
    );
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/>\n");
    html.push_str("<meta name=\"generator\" content=\"md-export\"/>\n");
    let date = escape(&request.date);
    let _ = writeln!(html, "<meta name=\"dcterms.created\" content=\"{date}\"/>");
    for author in &request.metadata.authors {
        let author = escape(author);
        let _ = writeln!(html, "<meta name=\"author\" content=\"{author}\"/>");
    }
    let _ = writeln!(html, "<title>{}</title>", escape(title));
    let font = font.unwrap_or_default();
    let _ = writeln!(html, "<style>\n{font}{}</style>\n</head>", style(options));
    html
}

fn style(options: &Options) -> String {
    let mut css = format!(
        ":root{{--font:{};--width:{};{}}}\n",
        options.font,
        options.width,
        code::colours(false)
    );
    css.push_str(STYLE);
    css.push_str(&code::classes());
    css.push('\n');
    // On paper it is light.
    let when = match options.is_dark {
        Some(false) => return css,
        Some(true) => "screen",
        None => "screen and (prefers-color-scheme:dark)",
    };
    let _ = writeln!(
        css,
        "@media {when}{{\n:root{{{}}}\n{DARK}}}",
        code::colours(true)
    );
    css
}

/// Each part of a combined document starts on a page of its own when printed.
fn parts<'a>(document: &'a Node, starts: &[usize], writer: &mut Writer<'a>) {
    let children = document.children();
    let first = starts.first().copied().unwrap_or(children.len());
    let ends = starts.iter().skip(1).copied().chain([children.len()]);
    let slice = |start: usize, end: usize| children.get(start..end).unwrap_or_default();
    writer.all(slice(0, first));
    for (start, end) in starts.iter().copied().zip(ends) {
        writer.part(slice(start, end));
    }
}

/// The headings in lists, each inside that of the one it belongs to.
fn contents<'a>(headings: &[(u8, &'a Node)], ids: &Ids, writer: &mut Writer<'a>) -> String {
    if headings.is_empty() {
        return String::new();
    }
    let mut html = String::from("<nav aria-label=\"Contents\">\n");
    let mut open: Vec<u8> = vec![];
    for (depth, heading) in headings {
        let is_below = open.last().is_none_or(|last| last < depth);
        if is_below {
            html.push_str("<ul>\n");
            open.push(*depth);
        } else {
            html.push_str("</li>\n");
            while matches!(open[..], [.., above, _] if above >= *depth) {
                html.push_str("</ul>\n</li>\n");
                open.pop();
            }
            // A level may be left out on the way down, but not on the way up.
            if let Some(last) = open.last_mut() {
                *last = *depth;
            }
        }
        writer.brief(heading);
        let text = writer.take();
        let id = ids
            .starts
            .get(&ptr::from_ref(*heading))
            .and_then(|ids| ids.first());
        let _ = write!(
            html,
            "<li><a href=\"{}\">{text}</a>",
            link_to(id.map_or("", String::as_str))
        );
    }
    html.push_str(&"</li>\n</ul>\n".repeat(open.len()));
    html.push_str("</nav>\n");
    html
}
