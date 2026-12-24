use std::collections::BTreeMap;

use serde_json::Value;

use crate::{Asset, Kind, Node};

/// Which nodes a transform wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    /// The node's `type`.
    pub kind: String,
    /// For code blocks, the language, in any case.
    pub lang: Option<String>,
}

impl Match {
    #[must_use]
    pub fn accepts(&self, kind: &Kind) -> bool {
        if self.kind != kind.name() {
            return false;
        }
        let Some(wanted) = &self.lang else {
            return true;
        };
        matches!(kind, Kind::Code { lang: Some(lang), .. } if lang.eq_ignore_ascii_case(wanted))
    }
}

/// What a transform is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// The document's creation date, in RFC 3339 and UTC.
    pub date: String,
    pub options: Value,
    pub nodes: Vec<Matched>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Matched {
    pub id: String,
    pub node: Node,
}

/// What a transform answers: each ID exactly once, in `replacements` or `errors`, unless an option is wrong.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Response {
    pub replacements: Vec<Replacement>,
    pub assets: BTreeMap<String, Asset>,
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Replacement {
    pub id: String,
    pub nodes: Vec<Node>,
}

/// An error, which needs an ID or an option, or a warning, which needs neither.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problem {
    pub id: Option<String>,
    /// The option with a bad value, dotted if it is inside a table. Stops the conversion.
    pub option: Option<String>,
    pub message: String,
    /// In the document; by default the node's first.
    pub line: Option<usize>,
}
