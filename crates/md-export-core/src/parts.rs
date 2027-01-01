//! Files that become part of a document, which transforms ask for.

use std::collections::{BTreeMap, BTreeSet};

use md_export_contract::{File, Form, Kind, Need, Node};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

use crate::{
    Context, Warning, controls,
    images::{self, has_scheme},
    limits::Notes,
    parse::parse_part,
    variables::{Filler, mark_escapes},
};

/// What would mean something else in a URL.
pub(crate) const UNSAFE: &AsciiSet = &CONTROLS.add(b' ').add(b'%').add(b'?').add(b'#');

/// Reads what one transform asks for.
pub(crate) struct Parts<'a> {
    context: &'a Context<'a>,
    /// Footnotes that the document has.
    notes: BTreeSet<String>,
}

impl<'a> Parts<'a> {
    pub(crate) fn new(context: &'a Context<'a>, root: &Node) -> Self {
        let notes = Notes::of(root).defined;
        Self {
            context,
            notes: notes.into_iter().map(Into::into).collect(),
        }
    }

    /// Adds one file to those the transform has, or why it cannot have it.
    pub(crate) fn add(
        &mut self,
        need: Need,
        files: &mut BTreeMap<String, File>,
        warnings: &mut Vec<Warning>,
    ) {
        let Need { path, form } = need;
        let file = files.entry(path.clone()).or_default();
        let has_it = match form {
            Form::Text => file.text.is_some(),
            Form::Mdast => file.mdast.is_some(),
        };
        if has_it {
            return;
        }
        let text = self.read(&path);
        let added = text.and_then(|text| {
            match form {
                Form::Text => file.text = Some(text),
                Form::Mdast => file.mdast = Some(self.parse(&path, &text, warnings)?),
            }
            Ok(())
        });
        if let Err(message) = added {
            file.error = Some(message);
        }
    }

    fn read(&self, path: &str) -> Result<String, String> {
        let data = self.context.files.read(path).map_err(|e| e.to_string())?;
        let text = String::from_utf8(data).map_err(|_| "not UTF-8 text")?;
        Ok(text
            .strip_prefix('\u{feff}')
            .map(Into::into)
            .unwrap_or(text))
    }

    /// Makes what it holds mean the same in the main document.
    fn parse(
        &mut self,
        path: &str,
        text: &str,
        warnings: &mut Vec<Warning>,
    ) -> Result<Node, String> {
        let mut found = vec![];
        let Context {
            variables,
            syntax,
            on_error,
            ..
        } = *self.context;
        let marked = (!variables.is_empty()).then(|| mark_escapes(text));
        let (text, mark) = marked
            .as_ref()
            .map_or((text, None), |(text, mark)| (&**text, Some(*mark)));
        let mut root = parse_part(text, syntax, mark, &mut found).map_err(|e| e.to_string())?;
        if let Some(mark) = mark {
            let mut filler = Filler {
                values: Some(variables),
                on_error,
                mark,
                warnings: &mut found,
            };
            filler.fill(&mut root).map_err(|e| e.to_string())?;
        }
        controls::clean(&mut root);
        images::check_names(&root).map_err(|e| e.to_string())?;
        for mut warning in found {
            warning.at.file = Some(path.into());
            // Another transform may have asked for the same file.
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
        let defined = Notes::of(&root).defined;
        let names: BTreeMap<_, _> = defined
            .into_iter()
            .map(|name| (name.to_owned(), self.unused(&format!("{path}:{name}"))))
            .collect();
        move_to(&mut root, path, &folder(path), &names);
        Ok(root)
    }

    fn unused(&mut self, name: &str) -> String {
        let mut name = name.to_owned();
        while !self.notes.insert(name.clone()) {
            name.push('+');
        }
        name
    }
}

/// The start of a URL to anything beside the file, or nothing if it is beside the main document.
pub(crate) fn folder(path: &str) -> String {
    let end = path
        .rfind(std::path::is_separator)
        .map_or(0, |last| last + 1);
    let folder = path[..end].replace(std::path::MAIN_SEPARATOR, "/");
    let folder = utf8_percent_encode(&folder, UNSAFE).to_string();
    if has_scheme(&folder) {
        return format!("./{folder}");
    }
    folder
}

fn move_to(node: &mut Node, path: &str, folder: &str, notes: &BTreeMap<String, String>) {
    node.data.get_or_insert_default().file = Some(path.into());
    match &mut node.kind {
        Kind::Link { url, .. } | Kind::Image { url, .. } if is_relative(url) => {
            url.insert_str(0, folder);
        }
        Kind::FootnoteDefinition { identifier, .. } | Kind::FootnoteReference { identifier } => {
            if let Some(name) = notes.get(identifier) {
                identifier.clone_from(name);
            }
        }
        _ => {}
    }
    for child in node.children_mut().into_iter().flatten() {
        move_to(child, path, folder, notes);
    }
}

pub(crate) fn is_relative(url: &str) -> bool {
    let decoded = percent_decode_str(url).decode_utf8_lossy();
    !(url.is_empty() || url.starts_with(['#', '/', '\\']) || has_scheme(&decoded))
}
