//! How a plugin has a node look.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, de::Error as _};
use serde_json::Value;

/// Any may be left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Look {
    /// The bar at the side of a box, its title and, lightly, its background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Colour>,
    /// The background, of a box or of text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Colour>,
    /// A line around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Colour>,
    /// That of text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// Of the title of a box, if not `accent`. Only the core gives it, for a design.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Colour>,
    /// How large text is, as a multiple of that around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
}

/// The same everywhere, or one for a light page and one for a dark one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, try_from = "Value")]
#[schemars(!try_from)]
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

    /// What it is on a dark page.
    #[must_use]
    pub fn dark(&self) -> &Tone {
        match self {
            Self::One(tone) | Self::Two { dark: tone, .. } => tone,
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

impl<'de> Deserialize<'de> for Tone {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from)?
            .try_into()
            .map_err(D::Error::custom)
    }
}

impl TryFrom<Value> for Colour {
    type Error = String;

    fn try_from(value: Value) -> Result<Self, String> {
        let tone = |value: &Value| match value {
            Value::String(text) => Tone::try_from(text.clone()),
            _ => Err(format!("{value} is not a colour")),
        };
        let Value::Object(both) = &value else {
            return tone(&value).map(Self::One);
        };
        let (Some(light), Some(dark)) = (both.get("light"), both.get("dark")) else {
            return Err(format!(
                "{value} is not a colour: it needs `light` and `dark`"
            ));
        };
        Ok(Self::Two {
            light: tone(light)?,
            dark: tone(dark)?,
        })
    }
}
