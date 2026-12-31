//! Random settings: of every option of our plugins, as their manifests have them, and of a design, as its JSON Schema does.
//!
//! Neither says all, so `number`, `length` and `of_option` have what the numbers and names can be. One that they lack is an
//! error, not skipped.

use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Path, PathBuf},
};

use proptest::{collection::vec, prelude::*, sample::select, strategy::Union};
use serde_json::{Map, Value, json};

use crate::Result;

type Table = Map<String, Value>;

const SCHEMA: &str = include_str!("../../../../md-export-contract/schemas/1/design.json");
/// The name of one that is there.
pub(super) const ICON: &str = "icon.svg";
/// More at once would hide each other.
const MOST: usize = 8;
/// These need other files, or are for others than the one who converts.
const LEFT_OUT: [&str; 4] = ["version", "options", "fonts", "git"];

/// One setting, by its names from the outside in, of which the first is `plugins` or `design`.
#[derive(Clone, Debug)]
pub(super) struct Change {
    pub(super) path: Vec<String>,
    pub(super) value: Value,
}

impl fmt::Display for Change {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        write!(to, "{}: {}", self.path.join("."), self.value)
    }
}

/// Of a plugin, with the files beside it that it names.
pub(super) struct Sample {
    pub(super) plugin: String,
    pub(super) text: String,
    files: Vec<PathBuf>,
}

impl Sample {
    pub(super) fn copy_files(&self, to: &Path) -> Result<()> {
        for file in &self.files {
            fs::copy(file, to.join(file.file_name().unwrap_or_default()))?;
        }
        Ok(())
    }
}

/// What a setting can be.
pub(super) struct Setting {
    path: Vec<String>,
    right: Option<BoxedStrategy<Value>>,
    wrong: Vec<Value>,
}

struct Kind {
    right: BoxedStrategy<Value>,
    wrong: Vec<Value>,
}

/// Some that are right together.
pub(super) fn right(settings: Vec<Setting>) -> impl Strategy<Value = Vec<Change>> {
    let changes = settings
        .into_iter()
        .filter_map(|Setting { path, right, .. }| {
            let change = right?.prop_map(move |value| Change {
                path: path.clone(),
                value,
            });
            Some(change.boxed())
        });
    vec(Union::new(changes), 1..=MOST)
}

/// One that is not.
pub(super) fn wrong(settings: Vec<Setting>) -> impl Strategy<Value = Vec<Change>> {
    let changes = settings.into_iter().flat_map(|setting| {
        let path = setting.path;
        setting.wrong.into_iter().map(move |value| Change {
            path: path.clone(),
            value,
        })
    });
    select(changes.collect::<Vec<_>>()).prop_map(|change| vec![change])
}

/// All that there are.
pub(super) fn all(root: &Path) -> Result<Vec<Setting>> {
    let mut found = vec![];
    for (name, manifest) in manifests(root)? {
        let at = ["plugins", &name, "options"].map(String::from).to_vec();
        if let Some(options) = manifest["defaults"].as_object() {
            found.push(Setting::unknown(&at));
            of_options(&at, options, &mut found)?;
        }
    }
    let schema: Value = serde_json::from_str(SCHEMA)?;
    of_schema(&["design".into()], &schema, &schema, &mut found)?;
    let designs = fs::read_dir(root.join("designs"))?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()));
    let mut designs = designs.collect::<Result<Vec<_>>>()?;
    designs.sort();
    let designs: Vec<_> = designs.iter().map(String::as_str).collect();
    found.push(Setting::new(
        ["design", "extends"].map(String::from).to_vec(),
        choice(&designs),
    ));
    Ok(found)
}

/// Of the plugins that have options.
pub(super) fn samples(root: &Path) -> Result<Vec<Sample>> {
    let mut found = vec![];
    let manifests = manifests(root)?.into_iter();
    for (plugin, manifest) in manifests.filter(|(_, it)| it["defaults"].is_object()) {
        let folder = root.join("plugins").join(&plugin);
        let text =
            fs::read_to_string(folder.join(manifest["sample"].as_str().ok_or("no sample")?))?;
        let mut files = vec![];
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            if text.contains(&*entry.file_name().to_string_lossy()) && entry.path().is_file() {
                files.push(entry.path());
            }
        }
        found.push(Sample {
            plugin,
            text,
            files,
        });
    }
    Ok(found)
}

fn manifests(root: &Path) -> Result<BTreeMap<String, Value>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(root.join("plugins"))? {
        let path = entry?.path().join("md-export-plugin.yaml");
        if path.is_file() {
            let manifest: Value = serde_saphyr::from_str(&fs::read_to_string(path)?)?;
            found.insert(
                manifest["name"].as_str().ok_or("no name")?.to_owned(),
                manifest,
            );
        }
    }
    Ok(found)
}

impl Setting {
    fn new(path: Vec<String>, kind: Kind) -> Self {
        let Kind { right, wrong } = kind;
        Self {
            path,
            right: Some(right),
            wrong,
        }
    }

    /// A name that no table has.
    fn unknown(at: &[String]) -> Self {
        Self {
            path: [at, &["no_such".into()]].concat(),
            right: None,
            wrong: vec![json!(1)],
        }
    }
}

fn of_options(at: &[String], options: &Table, found: &mut Vec<Setting>) -> Result<()> {
    for (name, default) in options {
        let path = [at, std::slice::from_ref(name)].concat();
        match default.as_object() {
            Some(inside) if !inside.is_empty() => of_options(&path, inside, found)?,
            _ => {
                let kind = of_option(&at[1], name, default).ok_or_else(|| {
                    format!("say in `settings.rs` what {} can be", path.join("."))
                })?;
                found.push(Setting::new(path, kind));
            }
        }
    }
    Ok(())
}

fn of_option(plugin: &str, name: &str, default: &Value) -> Option<Kind> {
    Some(match (plugin, name) {
        (_, "paper") => choice(&[
            "a3",
            "a4",
            "a5",
            "a6",
            "a7",
            "a8",
            "us-letter",
            "us-legal",
            "presentation-16-9",
        ]),
        (_, "margin") => length("margin", "page")?,
        (_, "font") => Kind {
            right: fonts(),
            wrong: vec![json!(3)],
        },
        (_, "font_size") => lengths(1.0, 100.0),
        (_, "code_theme") => choice(&["light", "dark"]),
        (_, "contents_depth") => Kind {
            right: (1..=6).prop_map(Into::into).boxed(),
            wrong: vec![json!(0), json!(7), json!(2.5), json!("3")],
        },
        ("html", "theme") => choice(&["auto", "light", "dark"]),
        ("html", "width") => choice(&["none", "48rem", "10ch", "300px", "200mm"]),
        ("mermaid", "theme") => choice(&["design", "default", "forest", "dark", "neutral", "base"]),
        ("png", "pages") => choice(&["together", "separate"]),
        ("png", "scale") => numbers(0.5, 3.0, &[json!(0), json!(9)]),
        _ if default.is_object() => table_of(plugin, name)?,
        _ if default.is_boolean() => yes_or_no(),
        _ if default.is_string() => Kind {
            right: select(vec!["", "Abbildung", "Größe:", "<b>&amp;", "*a*", "\"1\""])
                .prop_map(Into::into)
                .boxed(),
            wrong: vec![json!(3), json!(true)],
        },
        _ => return None,
    })
}

/// What is in one is up to the plugin.
fn table_of(plugin: &str, name: &str) -> Option<Kind> {
    Some(match (plugin, name) {
        ("mermaid", "config") => table(
            &[
                json!({ "flowchart": { "curve": "linear" } }),
                json!({ "fontSize": 30 }),
            ],
            json!(3),
        ),
        ("charts", "config") => table(
            &[
                json!({ "background": "#ffeeee" }),
                json!({ "axis": { "labelFontSize": 20 } }),
            ],
            json!(3),
        ),
        ("maths", "macros") => table(
            &[
                json!({ "R": "\\mathbb{R}" }),
                json!({ "two": ["#1 #2", 2] }),
            ],
            json!({ "R": 3 }),
        ),
        ("includes", "languages") => table(
            &[json!({ "ts": "text" }), json!({ "plugin.ts": "rust" })],
            json!({ "ts": 3 }),
        ),
        _ => return None,
    })
}

fn of_schema(at: &[String], part: &Value, schema: &Value, found: &mut Vec<Setting>) -> Result<()> {
    found.push(Setting::unknown(at));
    let fields = part["properties"]
        .as_object()
        .ok_or("a table without settings")?;
    for (name, field) in fields
        .iter()
        .filter(|(name, _)| !LEFT_OUT.contains(&name.as_str()) && *name != "extends")
    {
        let path = [at, std::slice::from_ref(name)].concat();
        let mut choices = vec![];
        let mut wrong = vec![];
        for (of, part) in alternatives(field, schema) {
            if part["properties"].is_object() {
                of_schema(&path, part, schema, found)?;
                continue;
            }
            let around = at.last().map_or("", String::as_str);
            let kind = of_field(&of, name, around, part)
                .ok_or_else(|| format!("say in `settings.rs` what {} can be", path.join(".")))?;
            choices.push(kind.right);
            wrong.extend(kind.wrong);
        }
        if !choices.is_empty() {
            let right = Union::new(choices).boxed();
            found.push(Setting::new(path, Kind { right, wrong }));
        }
    }
    Ok(())
}

/// What a field can be, each with the name that the schema has for it.
fn alternatives<'a>(field: &'a Value, schema: &'a Value) -> Vec<(String, &'a Value)> {
    let inside = |part: &'a Value| {
        let Some(name) = part["$ref"]
            .as_str()
            .and_then(|name| name.rsplit('/').next())
        else {
            return vec![(String::new(), part)];
        };
        let part = &schema["$defs"][name];
        if name != "Shade" && part["anyOf"].is_array() {
            return alternatives(part, schema);
        }
        vec![(name.to_owned(), part)]
    };
    match field["anyOf"].as_array() {
        Some(all) => all.iter().flat_map(inside).collect(),
        None => inside(field),
    }
}

/// The names that a field can have, if those are all it can.
fn names_of(part: &Value) -> Vec<&str> {
    let parts = part["oneOf"].as_array().into_iter().flatten().chain([part]);
    let names = parts.flat_map(|part| {
        let many = part["enum"].as_array().into_iter().flatten();
        many.chain(part.get("const")).filter_map(Value::as_str)
    });
    names.collect()
}

fn of_field(of: &str, name: &str, around: &str, part: &Value) -> Option<Kind> {
    let choices = names_of(part);
    Some(match (of, name) {
        ("Shade", _) => shade(name, around),
        ("Length", _) => length(name, around)?,
        _ if !choices.is_empty() => choice(&choices),
        // There is no logo or line that `true` could mean.
        (_, "logo" | "header" | "footer") if part["type"] == "boolean" => Kind {
            right: Just(json!(false)).boxed(),
            wrong: vec![json!(true), json!(3)],
        },
        (_, "logo" | "file") => Kind {
            right: Just(ICON.into()).boxed(),
            wrong: vec![json!("none.svg"), json!("../icon.svg"), json!(3)],
        },
        (_, "heading_font" | "body_font" | "code_font") => Kind {
            right: fonts(),
            wrong: vec![json!("a;b"), json!(""), json!(3)],
        },
        (_, "paper") => of_option("", name, part)?,
        (_, "left" | "middle" | "right") => Kind {
            right: select(vec![
                "",
                "{title}",
                "{authors} · {date}",
                "{page} / {pages}",
                "{logo}  {title}",
                "A < B & \"C\"",
                "Only for those who work on the harbour, and for nobody else who may find it",
            ])
            .prop_map(Into::into)
            .boxed(),
            wrong: vec![json!("{no_such}"), json!("{title"), json!(3)],
        },
        (_, "alt") => Kind {
            right: select(vec!["", "Acme <&> \"Co\""])
                .prop_map(Into::into)
                .boxed(),
            wrong: vec![json!(3)],
        },
        (_, "charts") => Kind {
            right: vec(colour(&NAMED), 1..9).prop_map(Into::into).boxed(),
            wrong: vec![json!(["red"]), json!("#112233")],
        },
        _ if part["type"] == "boolean" => yes_or_no(),
        (_, "line_height") => numbers(1.0, 3.0, &[json!(0.9), json!(3.1)]),
        (_, "letter_spacing") => numbers(-0.1, 1.0, &[json!(-0.2), json!(1.1)]),
        (_, "size") => numbers(0.5, 8.0, &[json!(0.4), json!(9), json!(-1)]),
        (_, "space" | "indent" | "above" | "below") => numbers(0.0, 20.0, &[json!(-1), json!(21)]),
        _ => return None,
    })
}

/// Of a design, by the setting that it is in.
fn length(name: &str, around: &str) -> Option<Kind> {
    Some(match (around, name) {
        ("page", "margin") => Kind {
            right: select(vec!["5mm", "1cm", "15mm", "0.8in", "80pt"])
                .prop_map(Into::into)
                .boxed(),
            wrong: vec![
                json!("-1mm"),
                json!("900mm"),
                json!("5"),
                json!("mm"),
                json!(5),
            ],
        },
        ("body", "size") => lengths(4.0, 48.0),
        ("logo", "height") => lengths(LOGO.0, LOGO.1),
        (_, "width" | "bar" | "radius") => lengths(0.0, 40.0),
        _ => return None,
    })
}

const LOGO: (f64, f64) = (4.0, 100.0);

fn choice(names: &[&str]) -> Kind {
    let names: Vec<Value> = names.iter().map(|name| json!(name)).collect();
    Kind {
        right: select(names).boxed(),
        wrong: vec![json!("no such"), json!(3), json!({ "a": 1 })],
    }
}

fn yes_or_no() -> Kind {
    Kind {
        right: any::<bool>().prop_map(Into::into).boxed(),
        wrong: vec![json!("maybe"), json!(1)],
    }
}

fn table(right: &[Value], wrong: Value) -> Kind {
    Kind {
        right: select(right.to_vec()).boxed(),
        wrong: vec![wrong, json!("text")],
    }
}

/// With the ends more often than the rest, as those are where mistakes are.
fn between(least: f64, most: f64) -> impl Strategy<Value = f64> {
    prop_oneof![
        1 => Just(least),
        1 => Just(most),
        3 => (least..most).prop_map(|number| (number * 100.0).round() / 100.0),
    ]
}

fn numbers(least: f64, most: f64, wrong: &[Value]) -> Kind {
    Kind {
        right: between(least, most).prop_map(Into::into).boxed(),
        wrong: [wrong, &[json!("text"), json!(true)]].concat(),
    }
}

/// In points.
fn lengths(least: f64, most: f64) -> Kind {
    Kind {
        right: between(least, most)
            .prop_map(|number| format!("{number}pt").into())
            .boxed(),
        wrong: vec![
            json!("-1pt"),
            json!(format!("{}pt", most + 1.0)),
            json!("12"),
            json!("pt"),
            json!(12),
        ],
    }
}

/// Those that come with md-export.
fn fonts() -> BoxedStrategy<Value> {
    select(vec!["Libertinus Serif", "Arimo", "DejaVu Sans Mono"])
        .prop_map(Into::into)
        .boxed()
}

/// Colours of a design that others can name.
const NAMED: [&str; 4] = ["quiet", "line", "soft", "page"];

fn shade(name: &str, around: &str) -> Kind {
    let wrong = [json!("red"), json!("#12"), json!(3)];
    // Any other of these could be made from itself.
    let (names, more) = if around == "colours" {
        (&["page"][..], json!(name))
    } else {
        (&NAMED[..], json!({ "light": "#000000" }))
    };
    Kind {
        right: colour(names),
        wrong: [&wrong[..], &[more]].concat(),
    }
}

fn colour(names: &[&'static str]) -> BoxedStrategy<Value> {
    let one = || {
        prop_oneof![
            2 => "#[0-9a-f]{6}",
            1 => select(vec!["#ffffff", "#000000", "#ffff00"]).prop_map(Into::into),
            1 => select(names.to_vec()).prop_map(Into::into),
        ]
        .prop_map(Value::from)
    };
    prop_oneof![
        3 => one(),
        1 => (one(), one()).prop_map(|(light, dark)| json!({ "light": light, "dark": dark })),
    ]
    .boxed()
}

/// Puts them in a table that has the rest, the later over the earlier.
pub(super) fn put(changes: &[Change], config: &mut Value) {
    for Change { path, value } in changes {
        let mut at = &mut *config;
        for name in path {
            if !at.is_object() {
                *at = json!({});
            }
            at = &mut at[name];
        }
        *at = value.clone();
    }
    // Nothing else of one makes sense without its file.
    if let Some(logo) = config
        .pointer_mut("/design/logo")
        .and_then(Value::as_object_mut)
    {
        logo.entry("file").or_insert_with(|| ICON.into());
    }
}

/// Whether a page in HTML starts with a list of contents, which no other format has an option for.
pub(super) fn has_contents(changes: &[Change]) -> bool {
    let mut all = changes.iter().rev();
    let last = all.find(|change| change.path == ["plugins", "html", "options", "contents"]);
    last.is_some_and(|change| change.value == true)
}
