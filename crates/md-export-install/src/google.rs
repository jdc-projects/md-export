//! Google Fonts, through [its CSS service](https://developers.google.com/fonts/docs/css2), which needs no account. What it
//! answers is not trusted.

use std::env;

use md_export_core::FontStyle::{self, Italic, Normal};
use read_fonts::{FontRef, TableProvider, types::NameId};
use reqwest::{StatusCode, redirect::Policy};

use crate::network::{Request, ask, refused};

/// Names another server to ask for everything, such as a mirror or that of a test.
const VARIABLE: &str = "MD_EXPORT_GOOGLE_FONTS";
/// Where the files are. The lock file has this address, even if they came from another server.
const FILES: &str = "https://fonts.gstatic.com";
const LARGEST_TEXT: u64 = 1 << 20;
/// The largest there are take about 25 MB.
const LARGEST_FONT: u64 = 100 << 20;

/// The weights that do for regular and bold text, the best first, as CSS has it.
const WEIGHTS: [[u16; 9]; 2] = [
    [400, 500, 300, 200, 100, 600, 700, 800, 900],
    [700, 800, 900, 600, 500, 400, 300, 200, 100],
];

/// Where each licence is, beside the folders of its fonts, with its SPDX identifier and what fonts have of its name or
/// address.
const LICENCES: [(&str, &str, &[&str]); 3] = [
    (
        "ofl/{}/OFL.txt",
        "OFL-1.1",
        &["Open Font License", "openfontlicense.org", "sil.org/OFL"],
    ),
    ("apache/{}/LICENSE.txt", "Apache-2.0", &["Apache License"]),
    ("ufl/{}/UFL.txt", "Ubuntu-font-1.0", &["Ubuntu Font Licen"]),
];

/// One style of a font, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Face {
    pub(crate) weight: u16,
    pub(crate) style: FontStyle,
    pub(crate) url: String,
}

/// Where things are.
pub(crate) struct Google {
    css: String,
    files: String,
    licences: String,
}

impl Google {
    pub(crate) fn new() -> Self {
        let other = env::var(VARIABLE).ok().filter(|other| !other.is_empty());
        let at = |usual: &str| {
            let place = other.as_deref().unwrap_or(usual);
            place.trim_end_matches('/').to_owned()
        };
        Self {
            css: at("https://fonts.googleapis.com"),
            files: at(FILES),
            licences: at("https://raw.githubusercontent.com/google/fonts/main"),
        }
    }

    /// The styles to have of a family: regular, bold, italic and bold italic, or those closest to them.
    pub(crate) fn faces(&self, family: &str) -> Result<Vec<Face>, String> {
        let all = (0..=1).flat_map(|italic| (1..=9).map(move |n| format!("{italic},{n}00")));
        let all: Vec<_> = all.collect();
        let name = family.replace(' ', "+");
        let url = format!(
            "{}/css2?family={name}:ital,wght@{}",
            self.css,
            all.join(";")
        );
        let css = match get(&url, LARGEST_TEXT)? {
            (StatusCode::OK, css) => css,
            (StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND, _) => {
                return Err("Google Fonts has no font of that name; capitals count".into());
            }
            (status, _) => return Err(refused(&url, status)),
        };
        let css = String::from_utf8_lossy(&css);
        let faces = self.read(&css, family);
        let faces = faces.ok_or_else(|| format!("{url} gave something other than whole fonts"))?;
        let wanted = [Normal, Italic].into_iter().flat_map(|style| {
            let of_style = faces.iter().filter(move |face| face.style == style);
            WEIGHTS.map(|weights| {
                let place = |face: &&Face| weights.iter().position(|w| *w == face.weight);
                of_style.clone().min_by_key(place).cloned()
            })
        });
        let mut wanted: Vec<_> = wanted.flatten().collect();
        wanted.dedup();
        Ok(wanted)
    }

    fn read(&self, css: &str, family: &str) -> Option<Vec<Face>> {
        // Browsers get a font in parts.
        if css.contains("unicode-range") {
            return None;
        }
        let rules = css.split("@font-face").skip(1);
        let faces: Option<Vec<_>> = rules.map(|rule| self.face(rule, family)).collect();
        faces.filter(|faces| !faces.is_empty())
    }

    fn face(&self, rule: &str, family: &str) -> Option<Face> {
        let of = |wanted: &str| {
            let mut settings = rule
                .split(['{', ';'])
                .filter_map(|line| line.split_once(':'));
            let found = settings.find(|(name, _)| name.trim() == wanted);
            found.map(|(_, value)| value.trim())
        };
        if of("font-family")?.trim_matches(['\'', '"']) != family {
            return None;
        }
        let url = of("src")?.strip_prefix("url(")?.split(')').next()?;
        let url = url.trim_matches(['\'', '"']);
        let weight = of("font-weight")?.parse().ok();
        Some(Face {
            weight: weight.filter(|weight| WEIGHTS[0].contains(weight))?,
            style: match of("font-style")? {
                "normal" => Normal,
                "italic" => Italic,
                _ => return None,
            },
            url: format!("{FILES}{}", path_in(url, &self.files)?),
        })
    }

    pub(crate) fn font(&self, url: &str, family: &str) -> Result<Vec<u8>, String> {
        let path = path_in(url, FILES);
        let path = path.ok_or_else(|| format!("{url:?} is not an address of Google Fonts"))?;
        let url = &format!("{}{path}", self.files);
        let (status, font) = get(url, LARGEST_FONT)?;
        if status != StatusCode::OK {
            return Err(refused(url, status));
        }
        check(&font, family).map_err(|error| format!("{url} {error}"))?;
        Ok(font)
    }

    /// The text of a family's licence, and its SPDX identifier if it is a known one. `font` is one of its files, for the few
    /// families whose folder has another name.
    pub(crate) fn licence(
        &self,
        family: &str,
        font: &[u8],
    ) -> Result<(Vec<u8>, Option<String>), String> {
        let folder = squeezed(family);
        for (path, identifier, _) in LICENCES {
            let url = format!("{}/{}", self.licences, path.replace("{}", &folder));
            match get(&url, LARGEST_TEXT)? {
                (StatusCode::OK, text) => return Ok((text, Some(identifier.into()))),
                (StatusCode::NOT_FOUND, _) => {}
                (status, _) => return Err(refused(&url, status)),
            }
        }
        let notice = names(
            font,
            &[
                NameId::COPYRIGHT_NOTICE,
                NameId::LICENSE_DESCRIPTION,
                NameId::LICENSE_URL,
            ],
        );
        let notice = notice.join("\n") + "\n";
        let known = LICENCES
            .iter()
            .find(|(.., names)| names.iter().any(|name| notice.contains(name)));
        let identifier = known.map(|(_, identifier, _)| (*identifier).into());
        Ok((notice.into_bytes(), identifier))
    }
}

fn path_in<'a>(url: &'a str, server: &str) -> Option<&'a str> {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/-_.".contains(c);
    let path = url.strip_prefix(server)?;
    (path.starts_with('/') && path.chars().all(is_plain)).then_some(path)
}

/// Follows no redirect, as all of these are where they say.
fn get(url: &str, most: u64) -> Result<(StatusCode, Vec<u8>), String> {
    let request = Request {
        token: None,
        redirects: Policy::none(),
        most,
    };
    ask(url, request)
}

/// Fails unless this is a font of that family.
fn check(font: &[u8], family: &str) -> Result<(), String> {
    let is_font = FontRef::new(font).is_ok_and(|font| font.cmap().is_ok() && font.head().is_ok());
    if !is_font {
        return Err("is not a font".into());
    }
    let family = squeezed(family);
    let names = names(
        font,
        &[NameId::FAMILY_NAME, NameId::TYPOGRAPHIC_FAMILY_NAME],
    );
    // Some have the weight in their name too, and a few leave out a word, such as Nanum Pen Script.
    let is_same = |name: &String| {
        let name = squeezed(name);
        !name.is_empty() && (name.starts_with(&family) || family.starts_with(&name))
    };
    if names.iter().any(is_same) {
        Ok(())
    } else {
        Err(format!("is another font: {}", names.join(", ")))
    }
}

/// What a font says of itself.
fn names(font: &[u8], wanted: &[NameId]) -> Vec<String> {
    let Ok(names) = FontRef::new(font).and_then(|font| font.name()) else {
        return vec![];
    };
    let records = names.name_record().iter();
    let mut found: Vec<_> = records
        .filter(|record| wanted.contains(&record.name_id()))
        .filter_map(|record| Some(record.string(names.string_data()).ok()?.to_string()))
        .collect();
    found.dedup();
    found
}

/// As the folders of the repository are named, and to compare names by.
pub(crate) fn squeezed(name: &str) -> String {
    let kept = name.chars().filter(char::is_ascii_alphanumeric);
    kept.collect::<String>().to_ascii_lowercase()
}
