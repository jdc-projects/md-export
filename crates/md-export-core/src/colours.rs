//! Works out the colours of a design for a light and a dark page.

use crate::series;
use md_export_contract::{Colour, DesignFile, Named, Paint, PictureColours, Shade, Tone};

/// The least contrast that text needs to be read, as WCAG has it.
const READABLE: f64 = 4.5;
/// What a colour that is too dark for a dark page gets, as less looks dull there.
const BRIGHT: f64 = 6.5;
/// The palest colour of highlighted code, of those in `code.rs`.
const PALEST_CODE: [Rgb; 2] = [Rgb([107.0, 107.0, 111.0]), Rgb([145.0, 152.0, 161.0])];
/// Of a line on a dark page.
const VISIBLE: f64 = 1.8;
/// Of the line around a box, as WCAG has it for what is not text.
const CLEAR_LINE: f64 = 3.0;
/// How much closer to its goal a colour gets at a time.
const STEPS: u32 = 50;
/// More names that lead to each other would be a circle.
const DEEPEST: usize = 8;

const BLACK: Rgb = Rgb([0.0; 3]);
const WHITE: Rgb = Rgb([255.0; 3]);
/// What HTML has as a dark page.
const DARK_PAGE: Rgb = Rgb([13.0, 17.0, 23.0]);
/// What formats have by themselves.
const TEXT: [Rgb; 2] = [Rgb([31.0, 35.0, 40.0]), Rgb([230.0, 237.0, 243.0])];
const QUIET: [Rgb; 2] = [Rgb([89.0, 99.0, 110.0]), Rgb([145.0, 152.0, 161.0])];
const LINK: [Rgb; 2] = [Rgb([5.0, 80.0, 174.0]), Rgb([108.0, 182.0, 255.0])];
const LINE: [Rgb; 2] = [Rgb([209.0, 217.0, 224.0]), Rgb([61.0, 68.0, 77.0])];
/// Of the text of a picture, so that there is room for a background in colour.
const CLEAR_TEXT: f64 = 7.0;
/// Of what is wrong in a picture: red, or orange or a dark red if most things are red.
const ALERTS: [Rgb; 3] = [
    Rgb([229.0, 72.0, 77.0]),
    Rgb([194.0, 104.0, 0.0]),
    Rgb([122.0, 20.0, 24.0]),
];
/// How much of its colour the background of a box has, as formats draw it.
const BOX_TINT: [f64; 2] = [0.07, 0.14];

/// Those that a design can name without setting them.
pub(crate) fn usual() -> [(&'static str, Colour); 3] {
    [("text", TEXT), ("quiet", QUIET), ("line", LINE)]
        .map(|(name, [light, dark])| (name, pair(light, dark)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rgb([f64; 3]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Light = 0,
    Dark = 1,
}

const MODES: [Mode; 2] = [Mode::Light, Mode::Dark];

impl Mode {
    fn page(self) -> Rgb {
        match self {
            Self::Light => WHITE,
            Self::Dark => DARK_PAGE,
        }
    }

    /// What stands out most from the page.
    fn ink(self) -> Rgb {
        match self {
            Self::Light => BLACK,
            Self::Dark => WHITE,
        }
    }
}

impl Rgb {
    fn read(tone: &str) -> Option<Self> {
        let digits = u32::from_str_radix(tone.strip_prefix('#')?, 16).ok()?;
        Some(Self::from_number(digits))
    }

    pub(crate) fn from_number(digits: u32) -> Self {
        let part = |shift: u32| f64::from((digits >> shift) & 0xff);
        Self([part(16), part(8), part(0)])
    }

    fn tone(self) -> Tone {
        let [red, green, blue] = self.0.map(f64::round);
        Tone::try_from(format!(
            "#{red:02x}{green:02x}{blue:02x}",
            red = part(red),
            green = part(green),
            blue = part(blue)
        ))
        .expect("it is a colour")
    }

    /// With `share` of the other in it.
    fn mix(self, other: Self, share: f64) -> Self {
        let mut mixed = self.0;
        for (part, other) in mixed.iter_mut().zip(other.0) {
            *part += (other - *part) * share;
        }
        // As it is written, so that what is checked is what is used.
        Self(mixed.map(f64::round))
    }

    /// How much light of each kind it is, from 0 to 1.
    pub(crate) fn light(self) -> [f64; 3] {
        self.0.map(|part| {
            let part = part / 255.0;
            if part <= 0.040_45 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    fn luminance(self) -> f64 {
        let [red, green, blue] = self.light();
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    pub(crate) fn contrast(self, other: Self) -> f64 {
        let (one, other) = (self.luminance(), other.luminance());
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    /// The first on the way to `goal` that is right, or else that.
    fn towards(self, goal: Self, is_right: impl Fn(Self) -> bool) -> Self {
        let steps = (0..STEPS).map(|step| self.mix(goal, f64::from(step) / f64::from(STEPS)));
        steps
            .into_iter()
            .find(|step| is_right(*step))
            .unwrap_or(goal)
    }

    /// As much of it as a light background can have, up to `most`, for `text` to be readable on it.
    fn tint(self, text: Self, most: f64) -> Self {
        let tint = self.mix(WHITE, 1.0 - most);
        tint.towards(WHITE, |it| is_readable(text, it))
    }

    /// White, or black where that would not be readable.
    fn opposite(self) -> Self {
        if self.contrast(WHITE) >= READABLE {
            WHITE
        } else {
            BLACK
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to 255"
)]
fn part(part: f64) -> u8 {
    part as u8
}

/// What the colours of a design are.
pub(crate) struct Colours<'a> {
    file: &'a DesignFile,
}

impl<'a> Colours<'a> {
    /// # Errors
    /// If a colour is made from itself.
    pub(crate) fn new(file: &'a DesignFile) -> Result<Self, String> {
        let colours = Self { file };
        for name in [
            "primary",
            "secondary",
            "accent",
            "text",
            "quiet",
            "line",
            "soft",
        ] {
            colours
                .named(name, Mode::Light, 0)
                .map_err(|()| format!("{name}: a colour that is made from itself"))?;
            colours
                .named(name, Mode::Dark, 0)
                .map_err(|()| format!("{name}: a colour that is made from itself"))?;
        }
        Ok(colours)
    }

    /// The one that the design has by this name, without what it falls back on.
    fn own(&self, name: &str) -> Option<&'a Shade> {
        let file = self.file;
        let others = file.colours.as_ref();
        match name {
            "primary" => file.primary.as_ref(),
            "secondary" => file.secondary.as_ref().or(file.primary.as_ref()),
            "accent" => file
                .accent
                .as_ref()
                .or(file.secondary.as_ref())
                .or(file.primary.as_ref()),
            "text" => file.text.as_ref(),
            "quiet" => others?.quiet.as_ref(),
            "line" => others?.line.as_ref(),
            _ => others?.soft.as_ref(),
        }
    }

    /// Fails for one that is made from itself.
    fn named(&self, name: &str, mode: Mode, depth: usize) -> Result<Option<Rgb>, ()> {
        if name.starts_with('#') {
            return Ok(Rgb::read(name));
        }
        if name == "page" {
            return Ok(Some(mode.page()));
        }
        if depth > DEEPEST {
            return Err(());
        }
        let (main, change) = match name.split_once('-') {
            Some((main, change)) => (main, Some(change)),
            None => (name, None),
        };
        let Some(shade) = self.own(main) else {
            return Ok(None);
        };
        let colour = self.exact(shade, mode, depth + 1)?;
        // Text that is dark on paper would be hard to see at night.
        let is_turned = main == "text"
            && mode == Mode::Dark
            && matches!(shade, Shade::One(Named(own)) if own.starts_with('#'));
        let colour = colour.map(|colour| {
            if is_turned {
                colour.mix(WHITE, 0.9)
            } else {
                colour
            }
        });
        Ok(colour.map(|colour| match (change, mode) {
            (Some("light"), Mode::Light) => colour.mix(WHITE, 0.92),
            (Some("light"), Mode::Dark) => colour.mix(DARK_PAGE, 0.8),
            (Some(_), Mode::Light) => colour.mix(BLACK, 0.4),
            (Some(_), Mode::Dark) => colour.mix(WHITE, 0.6),
            (None, _) => colour,
        }))
    }

    fn exact(&self, shade: &Shade, mode: Mode, depth: usize) -> Result<Option<Rgb>, ()> {
        let (Shade::One(Named(name))
        | Shade::Two {
            light: Named(name), ..
        }) = shade;
        let name = match shade {
            Shade::Two { dark, .. } if mode == Mode::Dark => &dark.0,
            _ => name,
        };
        self.named(name, mode, depth)
    }

    fn get(&self, shade: Option<&Shade>, mode: Mode) -> Option<Rgb> {
        // Circles were an error.
        self.exact(shade?, mode, 0).ok().flatten()
    }

    fn body(&self, mode: Mode) -> Rgb {
        let own = self.named("text", mode, 0).ok().flatten();
        readable(own.unwrap_or(TEXT[mode as usize]), mode.page())
    }

    /// For each kind of page.
    fn both(change: impl Fn(Mode) -> Option<Rgb>) -> Option<Colour> {
        let [light, dark] = MODES.map(change);
        Some(pair(light?, dark?))
    }

    /// For text on the page.
    pub(crate) fn ink(&self, shade: Option<&Shade>) -> Option<Colour> {
        Self::both(|mode| Some(readable(self.get(shade, mode)?, mode.page())))
    }

    /// For links on the page, and in boxes with a tint, whatever colour those have.
    pub(crate) fn link(&self) -> Option<Colour> {
        Self::both(|mode| self.link_in(mode))
    }

    fn link_in(&self, mode: Mode) -> Option<Rgb> {
        let link = readable(self.get(Some(&shade("accent")), mode)?, mode.page());
        let boxes = self.file.boxes.as_ref();
        if boxes.is_some_and(|boxes| boxes.tint == Some(false)) {
            return Some(link);
        }
        Some(link.towards(mode.ink(), |it| is_readable(it, strongest_tint(mode))))
    }

    /// For text on `fill`, if there is one, or else on the page. Without a colour of its own, it is that of the text.
    pub(crate) fn ink_on(&self, shade: Option<&Shade>, fill: Option<&Shade>) -> Option<Colour> {
        let on_fill = Self::both(|mode| {
            let fill = self.get(fill, mode)?;
            let own = self.get(shade, mode).unwrap_or_else(|| self.body(mode));
            Some(if own.contrast(fill) >= READABLE {
                own
            } else {
                fill.opposite()
            })
        });
        on_fill.or_else(|| self.ink(shade))
    }

    /// A block of colour, exactly as it is.
    pub(crate) fn block(&self, shade: Option<&Shade>) -> Option<Colour> {
        Self::both(|mode| self.get(shade, mode))
    }

    /// A line, which must also be seen on a dark page.
    pub(crate) fn line(&self, shade: Option<&Shade>) -> Option<Colour> {
        Self::both(|mode| {
            let own = self.get(shade, mode)?;
            Some(match mode {
                Mode::Light => own,
                Mode::Dark => own.towards(WHITE, |it| it.contrast(DARK_PAGE) >= VISIBLE),
            })
        })
    }

    /// The colour of a box, whose lines must be seen well enough to show where it ends.
    pub(crate) fn frame(&self, shade: Option<&Shade>) -> Option<Colour> {
        Self::both(|mode| {
            let own = self.get(shade, mode)?;
            Some(own.towards(mode.ink(), |it| it.contrast(mode.page()) >= CLEAR_LINE))
        })
    }

    /// For what plugins draw, which always has a light page behind it. There are none if the design has no colours.
    pub(crate) fn pictures(&self) -> Option<PictureColours> {
        let series = self.series();
        let light = Mode::Light;
        let named = |name: &str| self.get(Some(&shade(name)), light);
        let text = self.body(light);
        let text = text.towards(BLACK, |it| it.contrast(WHITE) >= CLEAR_TEXT);
        let paint = |colour: Rgb| Paint {
            colour: colour.tone(),
            clear: colour.towards(BLACK, is_seen).tone(),
            pale: colour.tint(text, 0.1).tone(),
            fill: colour.tint(text, 0.45).tone(),
            on: colour.opposite().tone(),
        };
        let main = named("primary").unwrap_or(*series.first()?);
        let main = main.towards(BLACK, is_seen);
        let soft = named("soft").unwrap_or(main.mix(WHITE, 0.94));
        let soft = soft.towards(WHITE, |it| is_readable(text, it));
        let quiet = named("quiet").unwrap_or(QUIET[0]);
        let quiet = quiet.towards(text, |it| is_readable(it, WHITE) && is_readable(it, soft));
        Some(PictureColours {
            series: series.into_iter().map(paint).collect(),
            main: paint(main),
            alert: paint(series::first_unlike(main, &ALERTS)),
            text: text.tone(),
            quiet: quiet.tone(),
            line: named("line").unwrap_or(LINE[0]).tone(),
            soft: soft.tone(),
        })
    }

    /// For things that differ: those of the design as they are, or else made from its main colours, and then others.
    fn series(&self) -> Vec<Rgb> {
        let get = |shade: &Shade| self.get(Some(shade), Mode::Light);
        let own: Vec<_> = self.file.charts.iter().flatten().filter_map(get).collect();
        let names = ["primary", "secondary", "accent"];
        let main: Vec<_> = names
            .into_iter()
            .filter(|_| own.is_empty())
            .filter_map(|name| get(&shade(name)))
            // Pale ones would be hard to see.
            .map(|own| own.towards(BLACK, is_seen))
            .collect();
        if own.is_empty() && main.is_empty() {
            return vec![];
        }
        series::fill(own, main)
    }

    /// A background that the text is readable on.
    pub(crate) fn background(&self, shade: Option<&Shade>) -> Option<Colour> {
        self.background_for(shade, |_| None)
    }

    /// One that links are readable on too.
    pub(crate) fn stripes(&self, own: Option<&Shade>) -> Option<Colour> {
        Self::both(|mode| {
            let text = self.body(mode);
            let link = self.link_in(mode);
            let is_clear = |back: Rgb| {
                let mut inks = [Some(text), link].into_iter().flatten();
                inks.all(|ink| ink.contrast(back) >= READABLE)
            };
            Some(self.get(own, mode)?.towards(mode.page(), is_clear))
        })
    }

    /// One that every colour of code is readable on too.
    pub(crate) fn code_background(&self, shade: Option<&Shade>) -> Option<Colour> {
        self.background_for(shade, |mode| Some(PALEST_CODE[mode as usize]))
    }

    fn background_for(
        &self,
        shade: Option<&Shade>,
        other: impl Fn(Mode) -> Option<Rgb>,
    ) -> Option<Colour> {
        Self::both(|mode| {
            let inks = [Some(self.body(mode)), other(mode)];
            let is_clear = |back| inks.iter().flatten().all(|ink| is_readable(*ink, back));
            Some(self.get(shade, mode)?.towards(mode.page(), is_clear))
        })
    }
}

/// Of the background of a box, whatever its colour.
fn strongest_tint(mode: Mode) -> Rgb {
    mode.page().mix(mode.ink(), BOX_TINT[mode as usize])
}

/// The least contrast between a colour and any tint that a box can have.
#[cfg(test)]
pub(crate) fn contrast_in_box(ink: &Colour) -> f64 {
    let palette = md_export_contract::Palette::default();
    let contrasts = MODES
        .map(|mode| tone_of(in_mode(ink, mode), mode, &palette).contrast(strongest_tint(mode)));
    contrasts[0].min(contrasts[1])
}

fn is_readable(text: Rgb, back: Rgb) -> bool {
    text.contrast(back) >= READABLE
}

/// Whether a thin line can be seen on a light page.
fn is_seen(line: Rgb) -> bool {
    line.contrast(WHITE) >= CLEAR_LINE
}

/// By its name, which must be one.
pub(crate) fn shade(name: &str) -> Shade {
    Shade::One(Named(name.into()))
}

fn pair(light: Rgb, dark: Rgb) -> Colour {
    if light == dark {
        Colour::One(light.tone())
    } else {
        Colour::Two {
            light: light.tone(),
            dark: dark.tone(),
        }
    }
}

fn readable(colour: Rgb, page: Rgb) -> Rgb {
    if colour.contrast(page) >= READABLE {
        return colour;
    }
    let (goal, enough) = if page.luminance() > 0.5 {
        (BLACK, READABLE)
    } else {
        (WHITE, BRIGHT)
    };
    colour.towards(goal, |it| it.contrast(page) >= enough)
}

/// What the title of a box with this colour has, on a block of it or on a tint, if not the colour itself.
pub(crate) fn title_ink(
    accent: &Colour,
    palette: &md_export_contract::Palette,
    is_filled: bool,
) -> Option<Colour> {
    let (light, dark) = match accent {
        Colour::One(tone) => (tone, tone),
        Colour::Two { light, dark } => (light, dark),
    };
    let ink = |tone: &Tone, mode: Mode| {
        let own = tone_of(tone, mode, palette);
        if is_filled {
            return own.opposite();
        }
        let back = mode.page().mix(own, BOX_TINT[mode as usize]);
        own.towards(mode.ink(), |it| it.contrast(back) >= READABLE)
    };
    let drawn = pair(ink(light, Mode::Light), ink(dark, Mode::Dark));
    let own = pair(
        tone_of(light, Mode::Light, palette),
        tone_of(dark, Mode::Dark, palette),
    );
    (drawn != own).then_some(drawn)
}

fn in_mode(colour: &Colour, mode: Mode) -> &Tone {
    match (colour, mode) {
        (Colour::One(tone), _)
        | (Colour::Two { light: tone, .. }, Mode::Light)
        | (Colour::Two { dark: tone, .. }, Mode::Dark) => tone,
    }
}

/// What a tone is, which may be the name of one of the document's own colours.
fn tone_of(tone: &Tone, mode: Mode, palette: &md_export_contract::Palette) -> Rgb {
    let (own, usual) = match tone.as_str() {
        "text" => (&palette.text, TEXT),
        "quiet" => (&palette.quiet, QUIET),
        "link" => (&palette.link, LINK),
        "line" => (&palette.line, LINE),
        hex => return Rgb::read(hex).unwrap_or(TEXT[mode as usize]),
    };
    let own = own.as_ref().map(|own| in_mode(own, mode));
    own.and_then(|own| Rgb::read(own.as_str()))
        .unwrap_or(usual[mode as usize])
}

/// The least contrast between two, on a light page or a dark one.
#[cfg(test)]
pub(crate) fn contrast(ink: &Colour, back: Option<&Colour>) -> f64 {
    let palette = md_export_contract::Palette::default();
    let read = |colour: &Colour, mode: Mode| tone_of(in_mode(colour, mode), mode, &palette);
    let contrast = |mode: Mode| {
        let back = back.map_or(mode.page(), |back| read(back, mode));
        read(ink, mode).contrast(back)
    };
    contrast(Mode::Light).min(contrast(Mode::Dark))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(tone: &Tone) -> Rgb {
        Rgb::read(tone.as_str()).unwrap()
    }

    fn check(paint: &Paint, text: Rgb) {
        let [clear, pale, fill] = [&paint.clear, &paint.pale, &paint.fill].map(read);
        assert!(clear.contrast(WHITE) >= CLEAR_LINE, "{paint:?}");
        let on = read(&paint.on).contrast(read(&paint.colour));
        assert!(on >= READABLE, "{paint:?}");
        for back in [pale, fill] {
            assert!(text.contrast(back) >= READABLE, "{text:?} on {paint:?}");
        }
    }

    #[test]
    fn pictures_are_clear_in_whatever_colour_a_design_has() {
        let part = |at: u32, by: u32| at / by % 6 * 51;
        for (at, text) in (0..216).zip(["#000000", "#1f2328", "#59636e", "#aaaaaa"].iter().cycle())
        {
            let [red, green, blue] = [part(at, 36), part(at, 6), part(at, 1)];
            let colour = format!("#{red:02x}{green:02x}{blue:02x}");
            let design = json!({ "version": 1, "primary": colour, "text": text, "charts": [colour], "colours": { "soft": colour } });
            let design = serde_json::from_value(design).unwrap();
            let pictures = Colours::new(&design).unwrap().pictures().unwrap();
            let text = read(&pictures.text);
            for paint in [&pictures.main, &pictures.alert]
                .into_iter()
                .chain(&pictures.series)
            {
                check(paint, text);
            }
            for ink in [text, read(&pictures.quiet)] {
                let least = ink.contrast(read(&pictures.soft)).min(ink.contrast(WHITE));
                assert!(least >= READABLE, "{pictures:?}");
            }
            let [main, alert] = [&pictures.main, &pictures.alert].map(|it| read(&it.colour));
            assert_eq!(
                series::first_unlike(main, &[alert, WHITE]),
                alert,
                "{colour}"
            );
            // Nobody sees a background that is nearly white, unless its colour is.
            let fill = read(&pictures.main.fill).contrast(WHITE);
            assert!(fill >= 1.3, "{colour}, {text:?}: {fill}");
        }
    }

    #[test]
    fn every_colour_of_code_is_readable_on_any_background() {
        for soft in [
            "#c0c0c0", "#ffff00", "#1d4ed8", "#ffffff", "#000000", "#f2dede",
        ] {
            let design = json!({ "version": 1, "colours": { "soft": soft } });
            let design = serde_json::from_value(design).unwrap();
            let colours = Colours::new(&design).unwrap();
            let back = colours.code_background(Some(&shade("soft"))).unwrap();
            let back = serde_json::to_value(back).unwrap();
            for (mode, is_dark) in [("light", false), ("dark", true)] {
                let back = Rgb::read(back[mode].as_str().unwrap()).unwrap();
                let mut inks = crate::code::inks(is_dark);
                let is_clear = |ink| is_readable(Rgb::read(ink).unwrap(), back);
                assert!(inks.all(is_clear), "{soft} when {mode} becomes {back:?}");
            }
        }
    }

    #[test]
    fn a_design_without_colours_has_none_for_pictures() {
        for file in [
            json!({ "version": 1, "body_font": "Arimo", "text": "#123456" }),
            // Named, but not there.
            json!({ "version": 1, "primary": "text", "accent": "quiet" }),
        ] {
            let file: DesignFile = serde_json::from_value(file).unwrap();
            assert_eq!(Colours::new(&file).unwrap().pictures(), None);
        }
    }
}
