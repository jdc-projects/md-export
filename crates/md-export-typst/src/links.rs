//! Finds where links lead.

use std::collections::BTreeMap;

use md_export_contract::Problem;
use md_export_render::{Places, problem};
use serde_json::Value;

/// Finds where links lead.
#[derive(Default)]
pub(crate) struct Links {
    places: Places,
    pub(crate) names: Vec<(String, String)>,
}

impl Links {
    /// Finds where each link leads, among what is drawn.
    pub(crate) fn follow(
        &mut self,
        root: &mut Value,
        notes: &mut BTreeMap<String, Value>,
        warnings: &mut Vec<Problem>,
    ) {
        self.add_ids(root);
        for note in notes.values_mut() {
            self.add_ids(note);
        }
        let mut missing = self.missing(root);
        for note in notes.values_mut() {
            missing.extend(self.missing(note));
        }
        missing.sort_by_key(|problem| problem.line);
        warnings.extend(missing);
    }

    fn add_ids(&mut self, view: &mut Value) {
        let mut names = take_names(view, "names");
        if view["type"] == "table"
            && view["data"]["headless"] != true
            && let Some(header) = view.pointer_mut("/children/0")
        {
            // It may be drawn again on each page, but a link must lead to one place.
            take_all_names(header, &mut names);
        }
        let mut id = view["id"].as_str().map(|id| self.places.add_heading(id));
        if let Some(id) = &id {
            view["id"] = id.as_str().into();
        }
        if self.name(names, &mut id) {
            view["place"] = id.into();
        }
        let mut end = None;
        if self.name(take_names(view, "endNames"), &mut end) {
            view["end"] = end.into();
        }
        for child in view
            .get_mut("children")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            self.add_ids(child);
        }
    }

    /// Lets links lead to a place by these names, and says whether it is a new one, which had no `id`.
    fn name(&mut self, names: Vec<String>, id: &mut Option<String>) -> bool {
        let had_id = id.is_some();
        for name in names {
            let is_new = if let Some(id) = &*id {
                self.places.add_name(&name, id)
            } else {
                *id = self.places.add(&name);
                id.is_some()
            };
            if let Some(id) = id.as_ref().filter(|_| is_new) {
                self.names.push((name, id.clone()));
            }
        }
        !had_id && id.is_some()
    }

    /// Turns links that lead nowhere into plain text, and gives a warning for each.
    fn missing(&self, view: &mut Value) -> Vec<Problem> {
        let mut missing = vec![];
        if view["type"] == "link" {
            match self.places.target(view["url"].as_str().unwrap_or_default()) {
                Ok(target) => view["target"] = target.into(),
                Err(message) => {
                    view["type"] = "span".into();
                    missing.push(Problem {
                        line: view["line"].as_u64().and_then(|line| line.try_into().ok()),
                        file: view["file"].as_str().map(Into::into),
                        ..problem(message)
                    });
                }
            }
        }
        if let Some(children) = view.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                missing.extend(self.missing(child));
            }
        }
        missing
    }
}

fn take_names(view: &mut Value, key: &str) -> Vec<String> {
    let data = view.get_mut("data");
    let names = data.and_then(|data| data.get_mut(key)).map(Value::take);
    let names = names.and_then(|names| serde_json::from_value(names).ok());
    names.unwrap_or_default()
}

fn take_all_names(view: &mut Value, names: &mut Vec<String>) {
    names.append(&mut take_names(view, "names"));
    for child in view
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        take_all_names(child, names);
    }
}
