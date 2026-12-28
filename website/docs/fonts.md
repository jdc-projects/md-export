---
description: The fonts that come with md-export, how to choose another, from Google Fonts or your computer, and what to do about missing characters.
---

# Fonts

md-export comes with a font for each use, and can use any other for body text: one from [Google Fonts](https://fonts.google.com),
which looks the same everywhere, or one on your computer.

## Built-in fonts

| Name               | For      | Styles                             | Licence                                                                  |
| ------------------ | -------- | ---------------------------------- | ------------------------------------------------------------------------ |
| `Libertinus Serif` | Text     | Regular, bold, italic, bold italic | [OFL 1.1](https://openfontlicense.org)                                   |
| `DejaVu Sans Mono` | Code     | Regular, bold, italic, bold italic | [Bitstream Vera and others](https://dejavu-fonts.github.io/License.html) |
| `Arimo`            | Diagrams | Regular, bold, italic, bold italic | [OFL 1.1](https://openfontlicense.org)                                   |
| `Noto Color Emoji` | Emoji    | Regular                            | [OFL 1.1](https://openfontlicense.org)                                   |

**Libertinus Serif**

![Two lines of text in Libertinus Serif, a font with serifs](images/font-libertinus-serif.png)

**DejaVu Sans Mono**

![Two lines of text in DejaVu Sans Mono, whose letters are all as wide](images/font-dejavu-sans-mono.png)

**Arimo**

![Two lines of text in Arimo, a font without serifs](images/font-arimo.png)

**Noto Color Emoji**

![Emoji in colour](images/font-noto-color-emoji.png)

A [PDF](plugins/pdf.md) or [PNG](plugins/png.md) uses Libertinus Serif for text. An [HTML page](plugins/html.md) uses the
font of the reader's system, `system-ui`, and a [Word file](plugins/docx.md) uses Calibri. Neither has any of these in it, except as shapes
in diagrams.

## Choose the font

Each format has a `font` option, for its body text and headings. In a PDF or PNG, that can be any of the first three above:

```yaml title="md-export.yaml"
version: 1
plugins:
  pdf:
    options:
      font: Arimo
```

| Font from                          | Looks the same everywhere | For others to convert it too            |
| ---------------------------------- | ------------------------- | --------------------------------------- |
| [md-export](#built-in-fonts)       | Yes, in a PDF or PNG      | Nothing                                 |
| [Google Fonts](#from-google-fonts) | Yes, in every format      | They run `md-export install` once       |
| Your computer                      | No                        | They install the font on theirs as well |

- **In a PDF or PNG, a font that is nowhere to be found is an error**, so nothing changes unnoticed.
- **In HTML and Word, one from your computer is only named.** A reader who does not have it sees another: their system's font in HTML,
  or one that Word picks.
- **For headings and code, choose fonts in a [design](designs.md#your-colours-and-fonts)**, which also sets that of the text in every format at once. Without one, code is in DejaVu Sans
  Mono, in Word in Consolas, or in HTML in the reader's own font for code. Diagrams, charts and formulas keep theirs, as their boxes are made to fit.
- **Only a config chooses fonts**, never a document.

## From Google Fonts

Add the names to `fonts`, as [Google Fonts](https://fonts.google.com) has them, and use them in any `font` option:

```yaml
version: 1
fonts: [Inter, Source Serif 4]
plugins:
  pdf:
    options:
      font: Source Serif 4
  html:
    options:
      font: Inter
```

Then install them. This lists what it will download, and asks first:

```bash
md-export install
```

From then on, converting needs no network. You need no account with Google.

- **`md-export.lock`**, beside your config, records exactly which files you got, so that everybody gets the same. Keep it with
  the config, such as in version control. The fonts themselves stay out of your project.
- **`md-export update`** gets the newest version of each, and changes the lock file. A new version can move a line break.
- **`md-export fonts install`** and **`md-export fonts update`** do the same for fonts alone, without
  [plugins](plugins/index.md#from-git).
- **In [CI](ci.md)**, run `md-export install --yes`, which does not ask.
- **You get regular, bold, italic and bold italic**, as far as the font has them. If it lacks one, the closest stands in:
  Lobster has only one style, so bold text looks like the rest in a PDF or PNG. A browser or Word may thicken or slant it instead.
- **Its licence is kept beside it**, in `~/.local/share/md-export-fonts`, or on Windows in `%LOCALAPPDATA%\md-export\fonts`. Those on
  Google Fonts let you use them in any document.

### In HTML

The page holds the font named by its `font` option, so readers need not have it. It has only the characters that the page
uses, often 20 to 60 KB for each style. A font under the Ubuntu licence goes in whole, which can add more than 1 MB.

### In Word

The file holds the font named by its `font` option, so Word shows it to readers who do not have it. It has every character, for
those who write more. That often adds up to 1 MB, but 10 MB or more for Chinese, Japanese or Korean.

A font without a regular style, such as one that is only bold, is only named. So is one whose maker does not allow it in files that others edit.
Readers without it see one that Word picks.

## Other languages

The built-in fonts have Latin, Greek and Cyrillic letters. They have no Chinese, Japanese or Korean, among others, and only
those for code for Arabic. If a PDF or PNG needs more, md-export looks in this order:

1. The font in the `font` option.
2. The built-in fonts.
3. The others in `fonts`, in their order.
4. The fonts on your computer, with a warning, as another computer may have different ones: `drawn with fonts from this computer: 日本`.
5. If none has a character, it is drawn as a box, with another warning: `drawn as boxes, as no font has them: 日本`.

For letters, a font in `fonts` comes before those for code. So to write some Japanese or Arabic, name a font that has it, such as
one of the [Noto](https://fonts.google.com/noto) fonts. It need not be in a `font` option:

```yaml
version: 1
fonts: [Noto Sans JP, Noto Sans Arabic]
```

In HTML and Word, the reader's browser or Word finds a font for what yours lacks.
