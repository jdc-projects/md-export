//! What Word's elements may hold, and in which order, from the schemas of ECMA-376. Only those that md-export writes are
//! here, so that a new one fails until somebody has looked it up.

use super::tree::Node;
use crate::Result;

const BLOCKS: &[&str] = &["w:p", "w:tbl", "w:sdt"];
const PARAGRAPH: &[&str] = &[
    "w:pStyle",
    "w:keepNext",
    "w:keepLines",
    "w:pageBreakBefore",
    "w:numPr",
    "w:pBdr",
    "w:shd",
    "w:tabs",
    "w:bidi",
    "w:spacing",
    "w:ind",
    "w:contextualSpacing",
    "w:jc",
    "w:outlineLvl",
    "w:sectPr", // of the pages up to here
];
const RUN: &[&str] = &[
    "w:rStyle",
    "w:rFonts",
    "w:b",
    "w:bCs",
    "w:i",
    "w:iCs",
    "w:strike",
    "w:noProof",
    "w:color",
    "w:spacing",
    "w:position",
    "w:sz",
    "w:szCs",
    "w:highlight",
    "w:u",
    "w:bdr",
    "w:shd",
    "w:vertAlign",
    "w:rtl",
    "w:lang",
];
const SIDES: &[&str] = &[
    "w:top",
    "w:left",
    "w:bottom",
    "w:right",
    "w:insideH",
    "w:insideV",
];

/// By name, for those whose content has an order.
const IN_ORDER: &[(&str, &[&str])] = &[
    ("w:abstractNum", &["w:multiLevelType", "w:lvl"]),
    ("w:docDefaults", &["w:rPrDefault", "w:pPrDefault"]),
    ("w:docPartObj", &["w:docPartGallery", "w:docPartUnique"]),
    (
        "w:font",
        &[
            "w:panose1",
            "w:charset",
            "w:family",
            "w:pitch",
            "w:embedRegular",
            "w:embedBold",
            "w:embedItalic",
            "w:embedBoldItalic",
        ],
    ),
    (
        "w:lvl",
        &[
            "w:start",
            "w:numFmt",
            "w:suff",
            "w:lvlText",
            "w:lvlJc",
            "w:pPr",
        ],
    ),
    ("w:num", &["w:abstractNumId", "w:lvlOverride"]),
    ("w:numPr", &["w:ilvl", "w:numId"]),
    ("w:numbering", &["w:abstractNum", "w:num"]),
    ("w:pBdr", SIDES),
    ("w:pPr", PARAGRAPH),
    ("w:rPr", RUN),
    ("w:sdt", &["w:sdtPr", "w:sdtContent"]),
    (
        "w:sectPr",
        &[
            "w:headerReference",
            "w:footerReference",
            "w:pgSz",
            "w:pgMar",
            "w:pgNumType",
            "w:titlePg",
            "w:docGrid",
        ],
    ),
    (
        "w:settings",
        &[
            "w:displayBackgroundShape",
            "w:embedTrueTypeFonts",
            "w:defaultTabStop",
            "w:evenAndOddHeaders",
            "w:compat",
        ],
    ),
    (
        "w:style",
        &[
            "w:name",
            "w:basedOn",
            "w:next",
            "w:link",
            "w:uiPriority",
            "w:semiHidden",
            "w:unhideWhenUsed",
            "w:qFormat",
            "w:pPr",
            "w:rPr",
            "w:tblPr",
            "w:tcPr",
            "w:tblStylePr",
        ],
    ),
    ("w:styles", &["w:docDefaults", "w:style"]),
    ("w:tbl", &["w:tblPr", "w:tblGrid", "w:tr"]),
    ("w:tblBorders", SIDES),
    ("w:tblCellMar", SIDES),
    (
        "w:tblPr",
        &[
            "w:tblStyle",
            "w:bidiVisual",
            "w:tblStyleRowBandSize",
            "w:tblW",
            "w:jc",
            "w:tblInd",
            "w:tblBorders",
            "w:tblLayout",
            "w:tblCellMar",
            "w:tblLook",
        ],
    ),
    ("w:tblStylePr", &["w:rPr", "w:tcPr"]),
    ("w:tcBorders", SIDES),
    ("w:tcMar", SIDES),
    (
        "w:tcPr",
        &["w:tcW", "w:tcBorders", "w:shd", "w:tcMar", "w:vAlign"],
    ),
    ("w:tr", &["w:trPr", "w:tc"]),
];

/// By name, for those whose content has none, after the first, which can only be first.
const IN_ANY_ORDER: &[(&str, &[&str])] = &[
    (
        "w:body",
        &[
            "",
            "w:p",
            "w:tbl",
            "w:sdt",
            "w:bookmarkStart",
            "w:bookmarkEnd",
            "w:sectPr",
        ],
    ),
    ("w:compat", &["", "w:compatSetting"]),
    ("w:document", &["", "w:body"]),
    ("w:drawing", &["", "wp:inline", "wp:anchor"]),
    ("w:endnote", &["", "w:p"]),
    ("w:endnotes", &["", "w:endnote"]),
    ("w:fonts", &["", "w:font"]),
    ("w:footnote", &["", "w:p", "w:tbl", "w:sdt"]),
    ("w:footnotes", &["", "w:footnote"]),
    ("w:ftr", &["", "w:p", "w:tbl"]),
    (
        "w:hyperlink",
        &["", "w:r", "w:bookmarkStart", "w:bookmarkEnd"],
    ),
    ("w:hdr", &["", "w:p", "w:tbl"]),
    ("w:lvlOverride", &["w:startOverride"]),
    (
        "w:p",
        &[
            "w:pPr",
            "w:r",
            "w:hyperlink",
            "w:bookmarkStart",
            "w:bookmarkEnd",
            "w:sdt",
        ],
    ),
    ("w:pPrDefault", &["w:pPr"]),
    (
        "w:r",
        &[
            "w:rPr",
            "w:t",
            "w:br",
            "w:tab",
            "w:sym",
            "w:drawing",
            "w:fldChar",
            "w:instrText",
            "w:footnoteReference",
            "w:footnoteRef",
            "w:endnoteRef",
            "w:separator",
            "w:continuationSeparator",
        ],
    ),
    ("w:rPrDefault", &["w:rPr"]),
    ("w:sdtContent", &["", "w:p", "w:r"]),
    ("w:sdtPr", &["", "w:alias", "w14:checkbox", "w:docPartObj"]),
    ("w:tabs", &["", "w:tab"]),
    ("w:tblGrid", &["", "w:gridCol"]),
    ("w:tc", &["w:tcPr", "w:p", "w:tbl", "w:sdt"]),
    ("w:trPr", &["", "w:cantSplit", "w:tblHeader"]),
];

/// These may be there more than once, unlike others whose content has an order.
const MANY: &[&str] = &[
    "w:lvl",
    "w:lvlOverride",
    "w:abstractNum",
    "w:num",
    "w:style",
    "w:tblStylePr",
    "w:tr",
    "w:tc",
];

pub(super) fn check(root: &Node) -> Result<()> {
    for node in root.all() {
        if node.name.starts_with("w:") {
            check_content(node)?;
        }
        if ["w:body", "w:tc", "w:footnote"].contains(&&*node.name) {
            check_blocks(node)?;
        }
        if node.name == "w:tblGrid" && node.children.len() > COLUMNS {
            return Err("a table has too many columns".into());
        }
    }
    Ok(())
}

fn check_content(node: &Node) -> Result<()> {
    let name = &node.name;
    let known = |list: &'static [(&str, &[&str])]| list.iter().find(|(parent, _)| parent == name);
    let mut last = None;
    for child in &node.children {
        let child = &child.name;
        let place = |names: &[&str]| {
            let place = names.iter().position(|name| name == child);
            place.ok_or_else(|| format!("<{child}> is in <{name}>"))
        };
        if let Some((_, names)) = known(IN_ORDER) {
            let place = Some(place(names)?);
            if place < last || place == last && !MANY.contains(&&**child) {
                return Err(format!("<{child}> comes too late in <{name}>").into());
            }
            last = place;
        } else if let Some((_, names)) = known(IN_ANY_ORDER) {
            if place(names)? == 0 && last.is_some() {
                return Err(format!("<{child}> is not first in <{name}>").into());
            }
            last = Some(0);
        } else {
            return Err(format!("<{child}> is in <{name}>").into());
        }
    }
    Ok(())
}

/// Word opens no table with more.
const COLUMNS: usize = 63;

/// Word repairs a cell that does not end with a paragraph, and joins tables without one between them.
fn check_blocks(node: &Node) -> Result<()> {
    let blocks: Vec<_> = node
        .children
        .iter()
        .map(|child| &*child.name)
        .filter(|name| BLOCKS.contains(name))
        .collect();
    if blocks.windows(2).any(|pair| pair == ["w:tbl", "w:tbl"]) {
        return Err("two tables are not apart".into());
    }
    if blocks.last() == Some(&"w:tbl") || blocks.is_empty() && node.name != "w:body" {
        return Err(format!("<{}> does not end with a paragraph", node.name).into());
    }
    Ok(())
}
