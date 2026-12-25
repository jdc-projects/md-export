use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Asset, Kind, Node};

/// The version of the contract, which both sides give.
pub const CONTRACT: u32 = 1;

/// Which nodes a transform wants.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// The node's `type`.
    #[serde(rename = "type")]
    pub kind: String,
    /// For code blocks, the language, in any case.
    pub lang: Option<String>,
}

impl Match {
    /// # Errors
    /// If no node can match.
    pub fn check(&self) -> Result<(), String> {
        if !Kind::NAMES.contains(&self.kind.as_str()) {
            return Err(format!("cannot match type {:?}", self.kind));
        }
        if self.lang.is_some() && self.kind != "code" {
            return Err(format!("{:?} has no `lang` to match", self.kind));
        }
        Ok(())
    }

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

/// Syntax that is ordinary text unless a transform asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Syntax {
    /// `$...$` and `$$...$$`.
    Math,
}

/// What a transform is given.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Request {
    /// The document's creation date, in RFC 3339 and UTC.
    pub date: String,
    pub options: Value,
    pub nodes: Vec<Matched>,
    /// Those it has asked for so far, by the path it gave.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, File>,
}

/// A file a transform asked for, in the forms it asked for, or why it cannot have it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct File {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mdast: Option<Node>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Matched {
    pub id: String,
    pub node: Node,
}

/// What a transform answers: only `needs`, or each ID exactly once in `replacements` or `errors`, unless an option is
/// wrong.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Response {
    pub contract: u32,
    /// Files to have before it can answer.
    pub needs: Vec<Need>,
    pub replacements: Vec<Replacement>,
    pub assets: BTreeMap<String, Asset>,
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Need {
    /// Relative to the main document.
    pub path: String,
    #[serde(rename = "as")]
    pub form: Form,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Form {
    Text,
    /// Parsed as the main document is, and safe to put in it.
    Mdast,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Replacement {
    pub id: String,
    pub nodes: Vec<Node>,
}

/// An error, which needs an ID or an option, or a warning, which needs neither.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub id: Option<String>,
    /// The option with a bad value, dotted if it is inside a table. Stops the conversion.
    pub option: Option<String>,
    pub message: String,
    /// In `file`; by default the node's first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// By default the node's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// What a renderer is given.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RenderRequest {
    pub date: String,
    pub format: String,
    pub options: Value,
    pub document: Node,
    pub metadata: Metadata,
    pub assets: BTreeMap<String, Asset>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub lang: Option<String>,
}

/// What a renderer answers: the file, or errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderResponse {
    pub contract: u32,
    #[serde(with = "crate::packed")]
    pub output: Vec<u8>,
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}
