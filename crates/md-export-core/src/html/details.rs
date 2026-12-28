//! Makes a box of what a reader can open and close.

use md_export_contract::{Attributes, Data, Kind, Node};

use super::{read::Reader, tree::Element};
use crate::boxes::{DETAILS, follow_name};

impl Reader<'_> {
    /// The first of its children is what always shows, if it says so.
    pub(super) fn details(&mut self, element: &Element) -> Option<Node> {
        let elements = self.elements;
        let ids = &element.children;
        let summary = ids.iter().find(|id| elements[**id].name() == "summary");
        let summary = summary.copied();
        let label = summary.and_then(|id| self.label(&elements[id]));
        let others: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| Some(*id) != summary)
            .collect();
        let mut children: Vec<_> = label.into_iter().collect();
        children.extend(self.blocks(&others));
        if children.is_empty() {
            return None;
        }
        let mut node = Node {
            kind: Kind::ContainerDirective {
                name: DETAILS.into(),
                attributes: Attributes {
                    title: None,
                    open: element.attribute("open").is_some(),
                },
                children,
            },
            position: Some(element.position),
            data: None,
        };
        follow_name(&mut node);
        Some(node)
    }

    fn label(&mut self, summary: &Element) -> Option<Node> {
        self.waiting.extend_from_slice(&summary.names);
        let mut blocks = self.blocks(&summary.children);
        let is_line =
            |node: &Node| matches!(node.kind, Kind::Paragraph { .. } | Kind::Heading { .. });
        let mut label = if blocks.len() == 1 && is_line(&blocks[0]) {
            blocks.pop()?
        } else {
            let children = self.lines(blocks);
            (!children.is_empty()).then_some(Node {
                kind: Kind::Paragraph { children },
                position: Some(summary.position),
                data: None,
            })?
        };
        label.data = Some(Data {
            directive_label: true,
            // Its marker would stay at the side.
            align: None,
            ..label.data.unwrap_or_default()
        });
        Some(label)
    }
}
