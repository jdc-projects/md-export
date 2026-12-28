//! The colours that a plugin gives a node.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Any may be left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Look {
    /// The bar at the side of a box, its title and, lightly, its background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Colour>,
    /// The background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// A line around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Colour>,
}

/// The same everywhere, or one for a light page and one for a dark one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, try_from = "AnyColour")]
pub enum Colour {
    One(Tone),
    Two { light: Tone, dark: Tone },
}

impl Colour {
    /// What it is on a light page, such as paper.
    #[must_use]
    pub fn light(&self) -> &Tone {
        match self {
            Self::One(tone) | Self::Two { light: tone, .. } => tone,
        }
    }
}

/// `#rrggbb`, or the name of one of the document's own colours.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct Tone(#[schemars(regex(pattern = "^(#[0-9a-fA-F]{6}|text|quiet|link|line)$"))] String);

/// The document's own.
const NAMES: [&str; 4] = ["text", "quiet", "link", "line"];

impl Tone {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it is the name of one of the document's own.
    #[must_use]
    pub fn is_name(&self) -> bool {
        !self.0.starts_with('#')
    }
}

impl TryFrom<String> for Tone {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let is_hex = text.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit())
        });
        if is_hex || NAMES.contains(&&*text) {
            return Ok(Self(text));
        }
        let names = NAMES.join(", ");
        Err(format!(
            "{text:?} is not a colour: it must be like \"#0969da\", or one of: {names}"
        ))
    }
}

/// Before it is checked, so that what is wrong can be said.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Colour")]
enum AnyColour {
    One(#[schemars(with = "Tone")] String),
    Two {
        #[schemars(with = "Tone")]
        light: String,
        #[schemars(with = "Tone")]
        dark: String,
    },
}

impl TryFrom<AnyColour> for Colour {
    type Error = String;

    fn try_from(colour: AnyColour) -> Result<Self, String> {
        Ok(match colour {
            AnyColour::One(tone) => Self::One(tone.try_into()?),
            AnyColour::Two { light, dark } => Self::Two {
                light: light.try_into()?,
                dark: dark.try_into()?,
            },
        })
    }
}
