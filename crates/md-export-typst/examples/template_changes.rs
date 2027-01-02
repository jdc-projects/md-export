//! Lists the changes to the files of the template that `mise run mutation-template` tries, each as JSON in a line.

use std::{env, error::Error, fs, ops::Range, path::Path};

use serde_json::json;
use typst::syntax::{LinkedNode, Source, SyntaxKind};

/// The name of a kind of change, and what is there instead.
type Change = (&'static str, String);

fn main() -> Result<(), Box<dyn Error>> {
    for path in env::args().skip(1) {
        let source = Source::detached(fs::read_to_string(&path)?);
        let name = Path::new(&path).file_name().and_then(|name| name.to_str());
        let mut found = vec![];
        collect(&LinkedNode::new(source.root()), &mut found);
        for (range, (kind, to)) in found {
            let (line, column) = source
                .lines()
                .byte_to_line_column(range.start)
                .ok_or("it is not in the file")?;
            let Range { start, end } = range;
            let change = json!({ "file": name, "line": line + 1, "column": column + 1, "start": start, "end": end, "kind": kind, "to": to });
            println!("{change}");
        }
    }
    Ok(())
}

fn collect(node: &LinkedNode, found: &mut Vec<(Range<usize>, Change)>) {
    found.extend(changes(node).into_iter().map(|one| (node.range(), one)));
    for child in node.children() {
        collect(&child, found);
    }
}

fn changes(node: &LinkedNode) -> Vec<Change> {
    let text = node.leaf_text().as_str();
    let parent = node.parent_kind();
    let is_condition = parent == Some(SyntaxKind::Conditional)
        && node.index() == 2 // after `if` and a space
        || parent.is_some_and(|parent| matches!(parent, SyntaxKind::SetRule))
            && node
                .prev_sibling_kind()
                .is_some_and(|kind| kind == SyntaxKind::If);
    let mut all: Vec<Change> = vec![];
    if is_condition && !matches!(node.kind(), SyntaxKind::Bool) {
        all.extend(["true", "false"].map(|to| ("condition", to.into())));
    }
    let other = match node.kind() {
        SyntaxKind::Lt => ">=",
        SyntaxKind::LtEq | SyntaxKind::GtEq => {
            all.push(("operator", text[..1].into()));
            if text == "<=" { ">" } else { "<" }
        }
        SyntaxKind::Gt => "<=",
        SyntaxKind::EqEq => "!=",
        SyntaxKind::ExclEq => "==",
        SyntaxKind::Plus => "-",
        SyntaxKind::Minus if parent == Some(SyntaxKind::Binary) => "+",
        SyntaxKind::Minus => "",
        SyntaxKind::Star if parent == Some(SyntaxKind::Binary) => "/",
        SyntaxKind::Slash => "*",
        SyntaxKind::And => "or",
        SyntaxKind::Or => "and",
        SyntaxKind::Bool if text == "true" => "false",
        SyntaxKind::Bool => "true",
        SyntaxKind::Ident if text == "min" => "max",
        SyntaxKind::Ident if text == "max" => "min",
        SyntaxKind::SetRule | SyntaxKind::ShowRule => "none",
        SyntaxKind::Int | SyntaxKind::Float | SyntaxKind::Numeric => {
            all.push(("number", larger(text)));
            return all;
        }
        _ => return all,
    };
    let kind = match node.kind() {
        SyntaxKind::SetRule | SyntaxKind::ShowRule => "rule",
        SyntaxKind::Bool => "value",
        SyntaxKind::Ident => "function",
        _ => "operator",
    };
    // At the boundary too.
    match text {
        "<" => all.push((kind, "<=".into())),
        ">" => all.push((kind, ">=".into())),
        _ => {}
    }
    all.push((kind, other.into()));
    all
}

/// Twice as much, or 1 instead of 0.
fn larger(number: &str) -> String {
    let unit = number.trim_start_matches(|one: char| one.is_ascii_digit() || one == '.');
    let value: f64 = number
        .strip_suffix(unit)
        .and_then(|value| value.parse().ok())
        .expect("the parser says that it is a number");
    let value = if value == 0.0 { 1.0 } else { value * 2.0 };
    format!("{value}{unit}")
}
