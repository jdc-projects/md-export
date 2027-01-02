---
search_title: Designs for Markdown documents
description: Choose how your documents look in PDF, Word, HTML and PNG with one setting, change its colours and fonts, or write a design of your own.
---

# Designs

A design is how your documents look. One setting changes it in every format:

```yaml title="md-export.yaml"
version: 1
design: modern
```

Or for one run:

```bash
md-export convert report.md --design modern
```

## Those that come with md-export

They are the same document each time. Without a design you have `plain`, the look of the [examples](examples.md).

### Modern

![A page with indigo headings, a tinted table header and rounded boxes](images/examples/design-modern.png)

`design: modern`. Sans-serif, with a large title and tinted backgrounds.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/modern/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/modern/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/modern/review.docx).

### Bold

![A page with a white title on a green block, a green table header and outlined boxes](images/examples/design-bold.png)

`design: bold`. The title is in white on a block of colour, and boxes are outlined.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/bold/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/bold/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/bold/review.docx).

### Formal

![A page with a navy title in the middle, justified serif text and a small table in the middle](images/examples/design-formal.png)

`design: formal`. A serif font, with a title in the middle and few lines.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/formal/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/formal/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/formal/review.docx).

### Compact

![A page with small text, teal headings and a striped table](images/examples/design-compact.png)

`design: compact`. Small text and little space, to get much on a page.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/compact/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/compact/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/compact/review.docx).

### Swiss

![A page with a very large black title, heavy lines, and text set in from the left](images/examples/design-swiss.png)

`design: swiss`. A very large title, heavy lines, and text set in from the headings.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/swiss/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/swiss/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/swiss/review.docx).

### Datasheet

![A page with white headings on black bars, a table with every line and a yellow note](images/examples/design-datasheet.png)

`design: datasheet`. White headings on black bars, and lines around every cell, for data and specifications.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/datasheet/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/datasheet/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/datasheet/review.docx).

## Your colours and fonts

Name the design in `extends`, and what to change:

```yaml title="md-export.yaml"
version: 1
design:
  extends: modern
  primary: "#12355b"
  secondary: "#c8102e"
```

| Option              | Changes                                                           | If you leave it out                                |
| ------------------- | ----------------------------------------------------------------- | -------------------------------------------------- |
| `primary`           | The title, headings and headers of tables                         | The design's own                                   |
| `secondary`         | Notes and quotes                                                  | Your `primary`, or the design's own                |
| `accent`            | Links                                                             | Your `secondary` or `primary`, or the design's own |
| `text`              | The text                                                          | The design's own                                   |
| `charts`            | A list of colours for diagrams and charts, for things that differ | Made from the others                               |
| `heading_font`      | The font of headings                                              | The design's own                                   |
| `body_font`         | The font of text                                                  | The design's own                                   |
| `code_font`         | The font of code                                                  | The design's own                                   |
| `corners`           | `square` or `round`, for boxes and code                           | The design's own                                   |
| `align`             | `left` or `justified` text                                        | The design's own                                   |
| `spacing`           | `tight`, `normal` or `roomy`                                      | `normal`                                           |
| `table_style`       | `minimal`, `lines`, `striped` or `grid`                           | The design's own                                   |
| `numbered_headings` | `true` for numbers such as `1.2`                                  | `false`, but `true` in `formal`                    |
| `logo`              | [Your logo](#logo-header-footer-and-cover)                        | None                                               |
| `header`, `footer`  | [The top and bottom of each page](#logo-header-footer-and-cover)  | The design's own                                   |
| `cover`             | `true` for [a cover](#logo-header-footer-and-cover)               | `false`                                            |

- **A colour** is `"#rrggbb"` in quotes, or `{ light: "#12355b", dark: "#9ec5fe" }` for a page that is light or [dark](plugins/html.md).
- **Text stays readable.** Where text would be too faint in your colour, such as yellow on white, it gets a darker shade of it. Lines and
  backgrounds keep the exact colour, and text on them is black or white if it has to be.
- **`plain` can be changed too**, for the usual look in your own colours.
- **Every design** offers these, but for `corners`, which only `plain`, `modern` and `compact` have, and `align`, which `swiss` does not.
- **Numbers** are also in lists of contents, and in links whose text is that of the heading. The title has none, unless there are several headings of level 1.
- **A font** is one that [comes with md-export](fonts.md#built-in-fonts), one [from Google Fonts](fonts.md#from-google-fonts) that you list in `fonts`,
  or one on your computer.

For example, `modern` with other corners, more space, stripes and numbers:

```yaml title="md-export.yaml"
version: 1
design:
  extends: modern
  corners: square
  spacing: roomy
  table_style: striped
  numbered_headings: true
```

![The same page with numbered headings, more space, a striped table and square boxes](images/examples/design-options.png)

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/options/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/options/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/options/review.docx).

## Logo, header, footer and cover

```yaml title="md-export.yaml"
version: 1
design:
  extends: modern
  logo: logo.svg
  header: { right: "{authors} · {date}" }
  footer: { left: "Internal", right: "{page} / {pages}" }
  cover: true
```

- **`logo`** is an SVG, PNG, JPEG, GIF or WebP in the folder of your config, or below it. Each design has a place for it at the top of the page.
  With `{ file: logo.svg, alt: Acme, height: 12mm }`, you also say what it is to those who cannot see it, and how tall it is.
- **`header` and `footer`** have a `left`, `middle` and `right`. What you leave out stays as in the design, `""` leaves a side empty, and `false` takes away the whole. Without a footer, a PDF has the page numbers of its own that it has without a design, unless `page_numbers` is `false`.
- **`{{name}}`** is the value of a [variable](variables.md).
- **In braces** you can use `{title}`, `{subtitle}`, `{authors}`, `{date}`, `{page}`, `{pages}` and `{logo}`. The first four come from the [front matter](front-matter.md) or job. If a document
  does not have one, the text next to it goes too, so no lone dot or dash stays behind.
- **They can also have** a `size`, `weight` and `colour`, a `line` like `{ width: 1pt, colour: primary }`, and a `bar` at the edge of the paper.
- **`cover`** puts the logo, title, authors and date on a page of their own, before all others.
- **HTML**, and an image of the whole document, have no pages. The header is there once at the start, the footer once at the end, without page numbers.

## Your own design

Start from the one that is closest to what you want:

```bash
md-export designs new acme --from modern
```

This makes `designs/acme/design.yaml` in your [config directory](config.md), and says where that is. The file has every setting as a comment that explains it, with the value of the design that you
started from, or an example if that has none. For a logo and two colours, put the logo beside it and add these lines, or change the ones there:

```yaml
primary: "#0f4c5c"
secondary: "#e36414"
logo: { file: logo.svg, alt: Acme }
```

Then look at it, on a sample document that has some of everything, and use it by its name in any project:

```bash
md-export designs preview acme
md-export convert report.md --design acme
```

The preview is `acme-preview.pdf` in the current directory, and replaces the last one.

To try something out first, add it to the preview, as in `--set primary=#aa0044 --set cover=true`. `md-export designs list` shows all there are, and `designs check` what is wrong with one.

### In a project

A name only works on your computer. For a project that others use too, keep the design in the project, and give its path:

```bash
md-export designs new ./ferries --from modern
```

A design is a folder with a `design.yaml`, which says what differs from the design that it extends:

```yaml title="ferries/design.yaml"
# A design of one's own. What it leaves out is as in the one that it extends.
version: 1
extends: modern
options: [primary, secondary, cover]

primary: "#0f4c5c"
secondary: "#e36414"

logo: { file: logo.svg, alt: Harbour Trust }
header: { bar: { colour: secondary } }
footer: { left: "{title} · {date}" }

headings:
  1: { size: 2.4, align: center, line_below: { width: 2pt, colour: secondary } }
  3: { colour: secondary }
tables:
  lines: all
  header: { fill: primary }
```

Give the folder in your config, starting with `.` or with a `/` in it. The path starts from the config's folder:

```yaml title="md-export.yaml"
version: 1
design: ./ferries
```

![A page with a title in the middle, a logo, orange lines and a table with a dark header](images/examples/design-own.png)

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/designs/own/review.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/designs/own/review.html) or [Word](https://md-export.jdc-projects.dev/examples/files/designs/own/review.docx). [Its files](https://github.com/jdc-projects/md-export/tree/trunk/examples/designs) also have a config for each design above.

Others can use it as they do ours, with `extends: ./ferries` and colours of their own. `options` says what they may change, by default all that the design it extends offers.
A design is only settings and a logo, not a program, so it needs no [trust](safety.md).

### For several projects

Put the design in a Git repository, and each project can take it from there, in its `md-export.yaml`:

```yaml
version: 1
design:
  git: https://github.com/acme/brand
  ref: v3
  path: design
```

```bash
md-export install
```

- **`ref`** is a tag, branch or commit, and **`path`** is the design's folder, if it is not at the top.
- **`md-export.lock`** beside your config records the exact commit, so that everybody gets the same. Keep it in version control.
- **When the design changes**, run `md-export update` in each project that should follow.
- **To change what it offers**, name it in `extends`:

  ```yaml
  design:
    extends: { git: https://github.com/acme/brand, ref: v3, path: design }
    cover: true
  ```

- **A private repository** needs a token, [as for plugins](plugins/index.md#from-git).

It needs no trust, unlike a plugin. A design can extend one from Git in the same way.

### Its fonts

A design can bring [fonts from Google Fonts](fonts.md#from-google-fonts), which `md-export install` gets with it:

```yaml title="design.yaml"
version: 1
extends: modern
fonts: [Inter]
body_font: Inter
heading_font: Inter
```

### Settings

`version: 1` is required. The options above are settings here too. The others:

| Setting       | What it has                                                                                                                                                                                                       |
| ------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `extends`     | The design to start from: a name, a folder that starts from this one, or one [from Git](#for-several-projects). By default `plain`                                                                                |
| `fonts`       | The [fonts from Google Fonts](#its-fonts) that it needs                                                                                                                                                           |
| `options`     | A list of the options that others may change                                                                                                                                                                      |
| `above_title` | `left`, `middle` and `right`, as in a header, but without page numbers, for what is above the title, on the same block of colour                                                                                  |
| `colours`     | `quiet`, for less important text, `line`, and `soft`, a background                                                                                                                                                |
| `page`        | `paper` and `margin`, as for a [PDF](plugins/pdf.md)                                                                                                                                                              |
| `body`        | `size`, `line_height`, `space` between paragraphs, `align` (`start` or `justify`), `indent`, which sets all but the largest headings in, and `lead`, the `size` and `colour` of a paragraph right after the title |
| `headings`    | For each level from `1`, the title, to `6`: `size`, `weight` (`regular` or `bold`), `italic`, `colour`, `align` (`start` or `center`), `letter_spacing`, `above`, `below`, `fill`, `line_above` and `line_below`  |
| `subtitle`    | `size`, `weight`, `italic`, `colour`, and the space `above` and `below`, for the [subtitle](front-matter.md) of a document. On a block of colour, it has the colour of the title                                  |
| `tables`      | `width` (`auto` or `full`), `align` (`start` or `center`), `lines` (`all`, `rows`, `ends` or `none`), `line`, `stripes`, and `header`, with `fill`, `colour` and `line`                                           |
| `boxes`       | `colour`, `bar`, the width of the one at the side, `border`, `tint`, `title_fill` and `radius`, for [callouts](plugins/callouts.md) and other boxes                                                               |
| `quotes`      | `size`, `weight`, `italic`, `colour`, `bar` and `indent`                                                                                                                                                          |
| `code`        | `fill`, `border` (`all`, `ends` or `none`), `line` and `radius`                                                                                                                                                   |
| `captions`    | `size`, `weight`, `italic`, `colour` and `align` (`start` or `center`), for [captions](markdown.md#captions) and their pictures. That of a table is where the table is                                            |

- **Lengths** have a unit: `body.size`, `margin`, `radius`, and the `width` of a line, such as `1.5pt` or `2mm`. Other sizes and spaces are multiples of the size of text, so `size: 2` is twice as large.
- **`line`, `line_above`, `line_below`, `border`** of a box and **`bar`** of a quote have a `width` and a `colour`: `{ width: 1pt, colour: primary }`.
- **A colour** can also be a name: `primary`, `secondary`, `accent`, `text`, `quiet`, `line`, `soft` or `page`. `primary-light` is a tint of it for backgrounds, and
  `primary-dark` a shade for text, and so for `secondary` and `accent`. Then it follows the colours that others choose. Without a value, `text`, `quiet` and `line` are those of md-export, and what names one of the others looks as usual.
- **`fill`** of a heading or header of a table puts it on a block of colour.

[Our own designs](https://github.com/jdc-projects/md-export/tree/trunk/designs) are such files too, to copy from. A setting that md-export does not know is an error.

## What wins

1. An option of a format that you set yourself, such as `font` or `margin` of [PDF](plugins/pdf.md).
2. `--design`.
3. The `design` of a [job](jobs.md), instead of the config's.
4. The config's `design`.

- **Word** has no round corners, so boxes are square there. It names fonts that readers have: Arial for Arimo, Cambria for Libertinus Serif, and Consolas for DejaVu Sans Mono.
- **HTML** names the fonts of our designs, and similar ones for readers without them. It has a dark version of each.
- **Diagrams and charts** have the colours of the design, unless they [set](plugins/mermaid.md) [their own](plugins/charts.md). If there are more things to tell apart than colours in `charts`, md-export adds others that people who are colour-blind can tell apart too, up to eight in all. Set at least one of `primary`, `secondary`, `accent` and `charts` for this.
- **Warnings** and other boxes that say what they are by their colour keep it.
- **A document cannot choose its design**, in its front matter or otherwise.
