use std::{collections::HashMap, fmt::Write, ptr};

use md_export_contract::{Band, COVER, Drawn, Kind, Node, Problem, RenderRequest, TITLE};
use md_export_render::{Places, collect_text, inline_images};

use crate::{
    band, code, design, fonts,
    notes::Notes,
    options::{Options, font},
    picture,
    write::{Writer, escape},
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
    let mut places = Places::default();
    let mut ids = Ids::default();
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
    parts(document, &request.parts, &mut writer);
    writer.all_notes();
    let body = writer.take();
    warnings.append(&mut writer.warnings);
    warnings.sort_by_key(|problem| problem.line);

    let has_title = document
        .children()
        .first()
        .and_then(Node::role)
        .is_some_and(|role| [COVER, TITLE].contains(&role));
    let front = title.filter(|_| is_combined && !has_title);
    let shown = shown(request, front, &body, &pictures);
    let mut faces = Faces {
        request,
        shown: &shown,
        css: None,
        named: vec![],
    };
    let name = options.font.trim_matches('"').to_owned();
    options.font = faces.add(&name, &options.font)?;
    let design = request.design.as_ref();
    let mut add =
        |name: Option<&String>| name.map(|name| faces.add(name, &font(name)?)).transpose();
    let heading_font = add(design.and_then(|design| design.heading_font.as_ref()))?;
    let code_font = add(design.and_then(|design| design.code_font.as_ref()))?;
    let more =
        design.map(|design| design::rules(design, heading_font.as_deref(), code_font.as_deref()));
    let bands = band::rules(request.header.as_ref(), request.footer.as_ref());
    let mut html = head(
        request,
        &options,
        &page_title,
        faces.css.as_deref(),
        &(more.unwrap_or_default() + &bands),
    );
    html.push_str(&shown);
    html.push_str("</html>\n");
    Ok(Drawn::File(html.into_bytes()))
}

/// The body of the page. `title` is that of a combined document.
fn shown(
    request: &RenderRequest,
    title: Option<&str>,
    body: &str,
    pictures: &HashMap<String, String>,
) -> String {
    let band = |band: &Option<Band>, tag| {
        let band = band.as_ref();
        band.map_or_else(String::new, |band| band::draw(band, tag, pictures))
    };
    let title = title.map_or_else(String::new, |title| {
        format!("<p class=\"title\">{}</p>\n", escape(title))
    });
    let header = band(&request.header, "header");
    let footer = band(&request.footer, "footer");
    format!("<body>\n{header}<main>\n{title}{body}</main>\n{footer}</body>\n")
}

/// The fonts that the page brings.
struct Faces<'a> {
    request: &'a RenderRequest,
    shown: &'a str,
    css: Option<String>,
    /// What each is called there.
    named: Vec<(String, String)>,
}

impl Faces<'_> {
    /// Gives what to call a font, whose name is also in `css`.
    fn add(&mut self, name: &str, css: &str) -> Result<String, Problem> {
        if let Some((_, own)) = self
            .named
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
        {
            return Ok(own.clone());
        }
        let count = self.css.iter().len() + self.named.len();
        let own = if count == 0 {
            fonts::NAME.into()
        } else {
            format!("{} {}", fonts::NAME, count + 1)
        };
        let used = match fonts::embed(name, &self.request.fonts, self.shown, &own)? {
            Some(rules) => {
                self.css.get_or_insert_default().push_str(&rules);
                format!("\"{own}\"")
            }
            // Only those of a design, as others were chosen for this format.
            None if self.request.design.is_some() => design::with_similar(name, css),
            None => css.into(),
        };
        self.named.push((name.into(), used.clone()));
        Ok(used)
    }
}

/// What links can lead to, by the node.
#[derive(Default)]
pub(crate) struct Ids {
    /// The IDs of what each node starts. A heading has its own first.
    pub(crate) starts: HashMap<*const Node, Vec<String>>,
    /// Those of what is after its last line.
    pub(crate) ends: HashMap<*const Node, Vec<String>>,
}

/// Gives IDs to all outside the definitions of footnotes, which may never be drawn, and lists the headings.
fn draw_all<'a>(node: &'a Node, ids: &mut Ids, places: &mut Places, listed: &mut Vec<&'a Node>) {
    match node.kind {
        Kind::FootnoteDefinition { .. } => return,
        Kind::Heading { .. } => {
            let id = places.add_heading(node.id().unwrap_or_default());
            ids.starts.insert(ptr::from_ref(node), vec![id]);
            listed.push(node);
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
    headings: &[&Node],
    inline: &HashMap<String, md_export_contract::Inline>,
) -> String {
    let first = || {
        let mut texts = vec![];
        collect_text(headings.first()?, inline, &mut texts);
        Some(texts.concat()).filter(|text| !text.trim().is_empty())
    };
    title
        .map(Into::into)
        .or_else(first)
        .unwrap_or_else(|| "Document".into())
}

/// `font` holds the rules for those that the page brings, and `design` those that come after all others.
fn head(
    request: &RenderRequest,
    options: &Options,
    title: &str,
    font: Option<&str>,
    design: &str,
) -> String {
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
    let _ = writeln!(
        html,
        "<style>\n{font}{}{design}</style>\n</head>",
        style(options)
    );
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
