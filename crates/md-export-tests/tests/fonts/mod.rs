//! Fonts from a server that answers as Google Fonts does. They are ones that md-export has, under another name.

use std::io::Read;

use base64::{Engine, prelude::BASE64_STANDARD};

use super::{Computer, Path, Result, ZipArchive, checksum, fs};

const INSTALL: [&str; 3] = ["fonts", "install", "--yes"];
const UPDATE: [&str; 3] = ["fonts", "update", "--yes"];
const EVERYTHING: [&str; 2] = ["install", "--yes"];
const MISSING: &str = "Brimo: not installed; run `md-export install`";
const USES_FONT: &str =
    "  html: { options: { font: Brimo } }\n  png: { options: { font: Brimo } }\n";
const SHOWS_FONTS: &str = "const { fonts } = await Bun.stdin.json();
const output = Buffer.from(JSON.stringify(fonts ?? null)).toString('base64');
await Bun.write(Bun.stdout, JSON.stringify({ contract: 1, output }));
";
pub(super) const STYLES: [(&str, u16, &str); 4] = [
    ("Regular", 400, "normal"),
    ("Bold", 700, "normal"),
    ("Italic", 400, "italic"),
    ("BoldItalic", 700, "italic"),
];

/// The file of a font under a name as long as its own.
fn font(style: &str, name: &str) -> Result<Vec<u8>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../md-export-text/fonts");
    let mut data = fs::read(folder.join(format!("Arimo-{style}.ttf")))?;
    let wide = |name: &str| -> Vec<u8> { name.encode_utf16().flat_map(u16::to_be_bytes).collect() };
    let (old, new) = (wide("Arimo"), wide(name));
    let mut at = 0;
    while let Some(next) = data[at..].windows(old.len()).position(|part| part == old) {
        at += next;
        data[at..at + old.len()].copy_from_slice(&new);
    }
    Ok(data)
}

impl Computer {
    fn with_fonts() -> Result<Self> {
        let computer = Self::new()?;
        computer.publish_font("Brimo", "v1", &STYLES)?;
        computer.publish("ofl/brimo/OFL.txt", b"SIL Open Font License")?;
        computer.names_fonts("[Brimo]", "")?;
        Ok(computer)
    }

    /// Also gives where its regular style is, and what is in it.
    fn with_installed_font() -> Result<(Self, std::path::PathBuf, Vec<u8>)> {
        let computer = Self::with_fonts()?;
        computer.succeeds(&INSTALL)?;
        let file = computer.installed_file("400-normal.ttf")?;
        let good = fs::read(&file)?;
        Ok((computer, file, good))
    }

    /// Makes the server have a font, or another version of one.
    pub(super) fn publish_font(
        &self,
        name: &str,
        version: &str,
        styles: &[(&str, u16, &str)],
    ) -> Result {
        let mut css = String::new();
        for (file, weight, style) in styles {
            let path = format!("s/{name}/{version}/{file}.ttf");
            let mut data = font(file, name)?;
            data.extend(version.as_bytes());
            let url = self.publish(&path, &data)?;
            css += &face(name, *weight, style, &url);
        }
        self.publish_css(name, &css)
    }

    fn publish_css(&self, name: &str, css: &str) -> Result {
        self.publish(&format!("css2/{name}"), css.as_bytes())?;
        Ok(())
    }

    fn names_fonts(&self, fonts: &str, more: &str) -> Result {
        let text = format!("version: 1\nfonts: {fonts}\nplugins:\n{more}  pdf: {{}}\n");
        Ok(fs::write(self.project().join("md-export.yaml"), text)?)
    }

    /// Converts this to a page.
    fn html(&self, text: &str) -> Result<String> {
        fs::write(self.project().join("page.md"), text)?;
        self.succeeds(&["convert", "page.md", "--format", "html"])?;
        Ok(fs::read_to_string(self.project().join("page.html"))?)
    }

    /// The names of the fonts in a Word file, and how many styles they have there.
    fn word(&self) -> Result<(String, usize)> {
        fs::write(self.project().join("page.md"), "Text")?;
        self.succeeds(&["convert", "page.md", "--format", "docx"])?;
        let mut file = ZipArchive::new(fs::File::open(self.project().join("page.docx"))?)?;
        let mut table = String::new();
        file.by_name("word/fontTable.xml")?
            .read_to_string(&mut table)?;
        let names = table.split("<w:font w:name=\"").skip(2);
        let names: Vec<_> = names.filter_map(|font| font.split('"').next()).collect();
        Ok((names.join(", "), table.matches("<w:embed").count()))
    }

    fn fonts_folder(&self) -> std::path::PathBuf {
        let data = self.home.path().join("data");
        data.join(if cfg!(windows) {
            "md-export/fonts"
        } else {
            "md-export-fonts"
        })
    }

    fn installed_file(&self, name: &str) -> Result<std::path::PathBuf> {
        let mut folders = fs::read_dir(self.fonts_folder())?;
        let folder = folders.next().ok_or("no font is installed")??;
        Ok(folder.path().join(name))
    }
}

fn face(name: &str, weight: u16, style: &str, url: &str) -> String {
    format!(
        "@font-face {{\n  font-family: '{name}';\n  font-style: {style};\n  font-weight: {weight};\n  src: url({url}) format('truetype');\n}}\n"
    )
}

#[test]
fn an_installed_font_works_without_the_network() -> Result {
    let mut computer = Computer::with_fonts()?;
    for format in ["pdf", "png", "html"] {
        computer.fails(&["convert", "page.md", "--format", format], MISSING)?;
    }
    // The config is not wrong.
    computer.succeeds(&["config", "check"])?;

    let said = computer.succeeds(&INSTALL)?;
    let expected = "To install, from Google Fonts:
  Brimo: regular, bold, italic, bold italic
Downloading Brimo
Installed Brimo
";
    assert_eq!(said, expected);
    assert_eq!(computer.succeeds(&INSTALL)?, "Every font is installed\n");
    let licence = fs::read_to_string(computer.installed_file("licence.txt")?)?;
    assert_eq!(licence, "SIL Open Font License");

    computer.server.kill()?;
    computer.names_fonts("[Brimo]", USES_FONT)?;
    computer.succeeds(&["convert", "page.md", "--format", "png"])?;
    let page = computer.html("Some **bold** text")?;
    assert_eq!(page.matches("@font-face{").count(), 2, "{page}");
    assert!(page.contains("font-src data:"), "{page}");
    Ok(())
}

#[test]
fn a_page_holds_only_the_font_it_needs() -> Result {
    let computer = Computer::with_fonts()?;
    let page = |licence: &str| -> Result<String> {
        let computer = &computer;
        fs::remove_dir_all(computer.server().join("ofl")).ok();
        fs::remove_dir_all(computer.server().join("ufl")).ok();
        computer.publish(licence, b"A licence")?;
        fs::remove_dir_all(computer.fonts_folder()).ok();
        fs::remove_file(computer.project().join("md-export.lock")).ok();
        computer.succeeds(&INSTALL)?;
        computer.html("Plain")
    };
    let without = page("ofl/brimo/OFL.txt")?;
    assert!(!without.contains("font-src"), "{without}");
    computer.names_fonts("[Brimo]", "  html: { options: { font: brimo } }\n")?;

    let small = page("ofl/brimo/OFL.txt")?;
    assert!(small.contains("data:font/woff2;base64,"), "{small}");
    assert!(small.len() < 60_000, "{}", small.len());
    assert!(!small.contains("font-weight:700;src"), "{small}");

    // This licence does not let a changed copy pass so easily.
    let whole = page("ufl/brimo/UFL.txt")?;
    let mut original = font("Regular", "Brimo")?;
    original.extend(b"v1");
    let original = BASE64_STANDARD.encode(original);
    assert!(whole.contains(&format!("data:font/ttf;base64,{original}")));
    Ok(())
}

#[test]
fn a_word_file_holds_the_font_if_it_may() -> Result {
    let computer = Computer::with_fonts()?;
    computer.names_fonts("[Brimo]", "  docx: { options: { font: brimo } }\n")?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.word()?, ("Brimo".into(), 4));

    let file = "s/Brimo/v1/Regular.ttf";
    let good = font("Regular", "Brimo")?;
    let find = |what: &[u8]| good.windows(what.len()).position(|bytes| bytes == what);
    let uses = table(&good, b"OS/2")? + 8;
    // The first name as that of the family on old Macs, which is not the one that Word goes by.
    let first = table(&good, b"name")? + 6;
    let mut old = good[first..first + 8].to_vec();
    old[..2].copy_from_slice(&[0, 1]);
    old[6..].copy_from_slice(&[0, 1]);
    // And each as a name that is not for Windows, so that it has none for Word.
    let names = first - 6;
    let count = usize::from(u16::from_be_bytes([good[names + 2], good[names + 3]]));
    let mut none = good[first..first + 12 * count].to_vec();
    for name in none.chunks_mut(12) {
        name[..4].copy_from_slice(&[0, 0, 0, 3]);
    }
    let list = find(b"OS/2").ok_or("no OS/2")?;
    let changes: [(usize, &[u8], usize); 7] = [
        (uses, &[0, 0x2], 0),
        (uses, &[0, 0x4], 0),
        (uses, &[0, 0x8], 4),
        (uses, &[0x2, 0x8], 0),
        (first, &old, 4),
        (first, &none, 0),
        (0, b"OTTO", 0),
    ];
    let convert = |at: usize, bytes: &[u8]| -> Result {
        let mut other = good.clone();
        other[at..at + bytes.len()].copy_from_slice(bytes);
        computer.publish(file, &other)?;
        fs::remove_dir_all(computer.fonts_folder())?;
        fs::remove_file(computer.project().join("md-export.lock"))?;
        computer.succeeds(&INSTALL)?;
        Ok(())
    };
    for (at, bytes, styles) in changes {
        convert(at, bytes)?;
        assert_eq!(computer.word()?.1, styles, "{at}: {bytes:?}");
    }
    convert(list, b"OS/X")?;
    computer.fails(
        &["convert", "page.md", "-o", "page.docx"],
        "not a font that works",
    )?;
    Ok(())
}

/// Where a table of a font starts.
fn table(font: &[u8], name: &[u8]) -> Result<usize> {
    let entry = font.windows(4).position(|bytes| bytes == name);
    let at = entry.ok_or("no such table")? + 8;
    Ok(u32::from_be_bytes(font[at..at + 4].try_into()?) as usize)
}

#[test]
fn plugins_and_fonts_install_together_or_alone() -> Result {
    let computer = Computer::with_fonts()?;
    computer.trust(&["someone"])?;
    let address = &computer.address;
    let plugin = format!("  shout: {{ git: {address}/someone/shout, ref: main }}\n");
    computer.names_fonts("[Brimo]", &plugin)?;

    computer.fails(&["install"], "nothing was installed")?;
    let said = computer.succeeds(&EVERYTHING)?;
    let expected = "  Brimo: regular, bold, italic, bold italic
Downloading shout
Installed shout
Downloading Brimo
Installed Brimo
";
    assert!(said.ends_with(expected), "{said}");
    let nothing = "Every plugin is installed\nEvery font is installed\n";
    assert_eq!(computer.succeeds(&EVERYTHING)?, nothing);
    let said = computer.succeeds(&["update", "--yes"])?;
    assert!(said.ends_with(nothing), "{said}");
    assert_eq!(computer.converts()?, "one hello");
    let both = computer.lock()?;

    // Each kind leaves the other's part of the lock file.
    fs::remove_file(computer.project().join("md-export.lock"))?;
    let said = computer.succeeds(&["plugins", "install", "--yes"])?;
    assert!(!said.contains("Brimo"), "{said}");
    computer.fails(&["convert", "page.md"], MISSING)?;
    let said = computer.succeeds(&INSTALL)?;
    assert!(!said.contains("shout"), "{said}");
    assert_eq!(computer.lock()?, both);

    computer.names_fonts("[]", "")?;
    let said = computer.succeeds(&INSTALL)?;
    assert_eq!(said, "The config names no fonts from Google Fonts\n");
    let said = computer.succeeds(&EVERYTHING)?;
    let expected = "The config takes no plugins or designs from Git repositories, and names no fonts from Google Fonts\n";
    assert_eq!(said, expected);
    Ok(())
}

#[test]
fn any_renderer_gets_the_fonts() -> Result {
    let computer = Computer::with_fonts()?;
    computer.trust(&["someone"])?;
    computer.commit("shout", &[("plugin.js", SHOWS_FONTS)])?;
    let address = &computer.address;
    let plugin = format!("  shout: {{ git: {address}/someone/shout, ref: main }}\n");
    computer.names_fonts("[]", &plugin)?;
    computer.succeeds(&EVERYTHING)?;
    assert_eq!(computer.converts()?, "null");

    computer.names_fonts("[Brimo]", &plugin)?;
    computer.succeeds(&EVERYTHING)?;
    let fonts = computer.converts()?;
    let fonts: Vec<serde_json::Value> = serde_json::from_str(&fonts)?;
    assert_eq!(fonts.len(), 4, "{fonts:?}");
    let mut first = fonts[0].clone();
    let path = first["path"].take();
    let path = Path::new(path.as_str().ok_or("no path")?);
    assert_eq!(path, computer.installed_file("400-normal.ttf")?);
    let expected = serde_json::json!({ "family": "Brimo", "weight": 400, "style": "normal", "licence": "OFL-1.1", "path": null });
    assert_eq!(first, expected);
    Ok(())
}

#[test]
fn the_closest_styles_stand_in_for_those_a_font_lacks() -> Result {
    let computer = Computer::with_fonts()?;
    let some = [("Regular", 300, "normal"), ("Bold", 900, "normal")];
    computer.publish_font("Brimo", "v1", &some)?;
    let said = computer.succeeds(&INSTALL)?;
    assert!(said.contains("  Brimo: weight 300, weight 900\n"), "{said}");
    computer.names_fonts("[Brimo]", USES_FONT)?;
    let page = computer.html("A **b** *c* ***d*** `e`")?;
    assert_eq!(page.matches("@font-face{").count(), 2, "{page}");
    computer.succeeds(&["convert", "page.md", "--format", "png"])?;
    Ok(())
}

#[test]
fn an_update_gets_what_the_server_has_now() -> Result {
    let computer = Computer::with_fonts()?;
    computer.succeeds(&INSTALL)?;
    let first = computer.lock()?;
    computer.publish_font("Brimo", "v2", &STYLES)?;
    assert_eq!(computer.succeeds(&INSTALL)?, "Every font is installed\n");

    // On another computer, the lock file still gives the first.
    fs::remove_dir_all(computer.fonts_folder())?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(computer.lock()?, first);
    computer.succeeds(&UPDATE)?;
    let second = computer.lock()?;
    assert!(
        second.contains("/v2/") && !second.contains("/v1/"),
        "{second}"
    );
    assert_eq!(computer.succeeds(&UPDATE)?, "Every font is installed\n");
    computer.succeeds(&["convert", "page.md"])?;
    Ok(())
}

#[test]
fn what_does_not_match_the_lock_file_is_not_used() -> Result {
    let (computer, file, good) = Computer::with_installed_font()?;
    fs::write(&file, "something else")?;
    computer.fails(
        &["convert", "page.md"],
        "Brimo: does not match the lock file; run `md-export install`",
    )?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(fs::read(&file)?, good);

    // Nor is it when the server has something else at the same address.
    let mut other = good.clone();
    other.extend(b"more");
    computer.publish("s/Brimo/v1/Regular.ttf", &other)?;
    fs::remove_dir_all(computer.fonts_folder())?;
    computer.fails(&INSTALL, "has changed since it was first installed")?;
    assert!(computer.lock()?.contains(&checksum(&good)));

    // The addresses are Google's, wherever the files came from, so that a lock file works with a mirror and without.
    let google = "\"https://fonts.gstatic.com/s/Brimo/v1/Regular.ttf\"";
    let lock = computer.lock()?;
    assert!(
        lock.contains(google) && !lock.contains("localhost"),
        "{lock}"
    );
    let path = computer.project().join("md-export.lock");
    fs::write(&path, lock.replace("gstatic.com", "elsewhere.example"))?;
    computer.fails(&INSTALL, "is not an address of Google Fonts")?;

    // Not even the config is right then.
    fs::write(&path, lock.replace("\"weight\": 400", "\"weight\": 65535"))?;
    computer.fails(
        &["config", "check"],
        "md-export.lock: Brimo has the weight 65535, not one from 1 to 1000",
    )
}

#[test]
fn a_damaged_font_is_replaced_once_there_is_a_good_one() -> Result {
    let (computer, file, good) = Computer::with_installed_font()?;
    let lock = computer.project().join("md-export.lock");

    // Also when the lock file is gone.
    fs::write(&file, "damaged")?;
    fs::remove_file(&lock)?;
    computer.succeeds(&INSTALL)?;
    assert_eq!(fs::read(&file)?, good);

    fs::write(&file, "damaged")?;
    computer.fails(&["config", "check"], "Brimo: does not match the lock file")?;
    let served = computer.server().join("s/Brimo");
    fs::rename(&served, computer.server().join("s/away"))?;
    computer.fails(&INSTALL, "404 Not Found")?;
    assert_eq!(fs::read(&file)?, b"damaged");
    fs::rename(computer.server().join("s/away"), &served)?;

    computer.succeeds(&INSTALL)?;
    fs::remove_file(computer.installed_file("licence.txt")?)?;
    computer.fails(&["convert", "page.md"], MISSING)?;
    computer.succeeds(&INSTALL)?;
    computer.succeeds(&["convert", "page.md"])?;
    Ok(())
}

/// Nanum Pen Script calls itself Nanum Pen.
#[test]
fn a_font_may_leave_out_part_of_its_name() -> Result {
    let computer = Computer::with_fonts()?;
    let url = computer.publish("s/Brimo.ttf", &font("Regular", "Brimo")?)?;
    let css = face("Brimo Script", 400, "normal", &url);
    computer.publish_css("Brimo Script", &css)?;
    computer.names_fonts(
        "[Brimo Script]",
        "  html: { options: { font: Brimo Script } }\n  docx: { options: { font: Brimo Script } }\n",
    )?;
    computer.succeeds(&INSTALL)?;
    assert!(computer.html("Text")?.contains("@font-face{"));
    assert_eq!(computer.word()?, ("Brimo".into(), 1));
    Ok(())
}

#[test]
fn an_older_lock_file_works() -> Result {
    let computer = Computer::with_fonts()?;
    let lock = computer.project().join("md-export.lock");
    fs::write(&lock, "{ \"version\": 1, \"plugins\": {} }")?;
    computer.fails(&["convert", "page.md"], MISSING)?;
    computer.succeeds(&INSTALL)?;
    computer.names_fonts("[]", "")?;
    computer.succeeds(&["convert", "page.md"])?;
    Ok(())
}

#[test]
fn only_a_font_of_that_name_is_installed() -> Result {
    let computer = Computer::with_fonts()?;
    let there = computer.publish("s/Brimo/v1/Regular.ttf", &font("Regular", "Brimo")?)?;
    let other = computer.publish("s/other.ttf", &font("Regular", "Other")?)?;
    let broken = computer.publish("s/broken.ttf", b"not a font")?;
    let missing = format!("{}/s/missing.ttf", computer.address);
    let moved = format!("{}/moved/s.ttf", computer.address);
    let good = face("Brimo", 400, "normal", &there);
    let odd = "gave something other than whole fonts";
    for (css, message) in [
        (
            face("Brimo", 400, "normal", &other),
            "is another font: Other",
        ),
        (face("Brimo", 400, "normal", &broken), "is not a font"),
        (face("Brimo", 400, "normal", &missing), "404 Not Found"),
        (face("Brimo", 400, "normal", &moved), "302 Found"),
        (face("Other", 400, "normal", &there), odd),
        (face("Brimo", 450, "normal", &there), odd),
        (face("Brimo", 400, "slanted", &there), odd),
        (face("Brimo", 400, "normal", "https://a.example/a.ttf"), odd),
        (face("Brimo", 400, "normal", "http://localhost/a.ttf"), odd),
        (good.replace("src:", "unicode-range: U+1;\n  src:"), odd),
        ("<html></html>".into(), odd),
        ("a".repeat((1 << 20) + 1), "is larger than 1 MB"),
    ] {
        computer.publish_css("Brimo", &css)?;
        computer.fails(&INSTALL, message)?;
        assert!(!computer.project().join("md-export.lock").exists());
    }
    computer.publish_css("Brimo", &good)?;
    computer.names_fonts("[Brimo, Crimo, Drimo]", "")?;
    let missing = "Google Fonts has no font of that name; capitals count";
    let both = format!("fonts: Crimo: {missing}\nfonts: Drimo: {missing}");
    computer.fails(&INSTALL, &both)
}

/// For a licence that is not where that of others is, the font's own text says which it is.
#[test]
fn a_font_brings_its_licence_itself_if_it_must() -> Result {
    let computer = Computer::with_fonts()?;
    fs::remove_dir_all(computer.server().join("ofl"))?;
    computer.succeeds(&INSTALL)?;
    let licence = fs::read_to_string(computer.installed_file("licence.txt")?)?;
    assert!(licence.contains("Copyright"), "{licence}");
    assert!(computer.lock()?.contains("\"licence\""), "{licence}");
    Ok(())
}

#[test]
fn a_users_own_config_can_name_fonts() -> Result {
    let computer = Computer::with_fonts()?;
    computer.succeeds(&INSTALL)?;
    let config = computer.home.path().join("config/md-export");
    fs::create_dir_all(&config)?;
    for name in ["md-export.yaml", "md-export.lock"] {
        fs::rename(computer.project().join(name), config.join(name))?;
    }
    assert_eq!(computer.succeeds(&INSTALL)?, "Every font is installed\n");
    computer.succeeds(&["convert", "page.md"])?;
    Ok(())
}
