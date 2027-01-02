# Designs

A design is how documents look, in every format alike.

```yaml
design: modern # one of ours
```

```yaml
design: # one of ours, in one's own colours
  extends: modern
  primary: "#12355b"
  secondary: "#c8102e"
```

```yaml
design: acme # one's own, by its name
```

```yaml
design: ./acme # a folder with a design.yaml
```

```yaml
design: # one from a Git repository
  git: https://github.com/acme/brand
  ref: v3 # or a branch or commit
  path: design # optional: its folder there
```

- `design` is a setting of the [config](configuration.md), or of one job, which replaces the config's. `--design` takes a name or a
  folder, and replaces both.
- **Data only.** A design holds no code, CSS or templates, so it needs no trust. An unknown setting or a bad value is an error
  that names it.
- **For all formats.** No setting is for one format alone. What a format cannot draw, such as round corners in Word, it draws as
  near as it can.
- A document cannot choose a design, as its front matter is not trusted to name a file.
- **An option of a renderer that the user sets wins** over the design, such as `font` of `pdf`.
- What a transform says of a node, such as the colour of a warning, stays.

## Names

- **What starts with a dot or has a slash is a path**, from the folder of the config or design that has it. Anything else is a name.
- **Ours come first in the list, but never win:** one's own in `designs/` of the [user config directory](configuration.md#precedence), each in a folder with its name, cannot have the name of one of ours. That is an
  error, so that a config means the same everywhere.
- A name that is not found is an error that lists those there are, and says that a path is better for a project that others use.
- `config check` says in which folder the design is.

| Command                | Does                                                                                                                                                                                                                                                                                       |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `designs list`         | Lists ours and one's own, where these are, and what can be changed in each. One with a mistake is still listed                                                                                                                                                                             |
| `designs new NAME`     | Makes a folder with a `design.yaml` that extends another, `--from`, and has every setting as a comment: with the value of that design, so that nothing changes if it is set, or marked as an example. A path to that design is relative, so that a project can move. Never writes over one |
| `designs preview NAME` | Converts a sample document that has something of all that a design changes. `--set` changes an option. By default `NAME-preview.pdf`, which it replaces. Uses nothing of the config but its fonts                                                                                          |
| `designs check NAME`   | Says what is wrong with one, without converting                                                                                                                                                                                                                                            |

## From Git

For a design that several projects follow, so that it can change in one place.

- **It works as [plugins from Git](configuration.md#plugins-from-git) do**, with the same code: `install`, `update`, the lock file and tokens for private
  repositories. Converting never downloads one.
- **`extends` takes the same**, in a config, to change what the design offers, and in a design. `install` also gets the designs that others extend, and asks only
  once, before the first, as they are data.
- **It needs no trust**, as it is data. A plugin in the same repository still does.
- **It stays in its repository.** A path in it that leads out of there is an error, and so is a link, as none are installed. Its logo is in its own folder, as that of any
  design. By name, it can extend only ours, as it has to look the same for everyone.
- **Installed designs** are in `$XDG_DATA_HOME/md-export-designs`; on Windows, `%LOCALAPPDATA%\md-export\designs`. They are apart from plugins, as one of the same
  repository may lack what the plugin downloads.
- **The lock file** has the commit of each, and changes only once all that they need is there. So an `update` to a design with a mistake leaves the project as it was. A version before 2.5 refuses one with designs, instead of losing them.
- **No gallery or registry.** The website can link to good ones.

## Fonts

- **`fonts`** in a `design.yaml` lists those it needs from Google Fonts, as [in a config](configuration.md#fonts-from-google-fonts), besides those of the design it extends. This
  works for a design by name or path too.
- `install` gets those of the designs that the config and its jobs name, and the config's lock file has them. For one that only `--design` names, the error says
  that a config has to name it.

## Options

Those that users of a design may change, in the config or in a design that extends it.

| Option                                   | Used for                                                                       | If left out                                  |
| ---------------------------------------- | ------------------------------------------------------------------------------ | -------------------------------------------- |
| `primary`                                | Title, headings, headers of tables                                             | The design's own                             |
| `secondary`                              | Notes, quotes                                                                  | `primary`, if that is set                    |
| `accent`                                 | Links                                                                          | `secondary`, if that is set, or `primary`    |
| `text`                                   | The text                                                                       | The design's own                             |
| `charts`                                 | A list of colours, for several series                                          | [Made from the others](#diagrams-and-charts) |
| `heading_font`, `body_font`, `code_font` | A font of md-export or from the `fonts`                                        | The design's own, or else that of the format |
| `corners`                                | `square` or `round`, of boxes and code                                         | The design's own                             |
| `align`                                  | `left` or `justified` text                                                     | The design's own                             |
| `spacing`                                | `tight`, `normal` or `roomy`                                                   | `normal`, which is the design's own          |
| `table_style`                            | `minimal`, `lines`, `striped` or `grid`                                        | The design's own                             |
| `numbered_headings`                      | Whether [headings have numbers](#numbers-of-headings)                          | The design's own                             |
| `logo`                                   | [A picture](#around-the-document): a file, or its `file`, `alt` and `height`   | None                                         |
| `header`, `footer`                       | [What is at the top and bottom of each page](#around-the-document), or `false` | The design's own                             |
| `cover`                                  | Whether there is [a page before all others](#around-the-document)              | `false`                                      |

- **`corners` to `numbered_headings` are short ways** to set several of the settings below, and the core works these out. So renderers need nothing for an
  option but `spacing`. In one file, a setting of its own wins over an option, but
  `spacing` changes that too.
- `spacing` makes all spaces between lines, paragraphs and headings smaller or larger, in the proportions of the design.
  It does not matter who sets these: the design, or the format where the design leaves them out. So plugins get the factor, as `spacing`.
- `table_style` changes lines and stripes. A header keeps its colours, but for `minimal`, which has no backgrounds.
- **Which of ours offers what** goes by its look: `swiss` is set flush left, and only `plain`, `modern` and `compact` can have round corners.
- A design lists those it offers in `options`. Without a list, they are those of the design it extends. Another one is an error
  that names those there are.
- The config takes only these. All other settings are for a `design.yaml`, which can change them whatever the design that it
  extends offers.

## The file

```yaml
version: 1
extends: plain # the default
options: [primary, secondary]

primary: "#4f46e5"
body_font: Arimo

colours:
  quiet: "#59636e"
body:
  size: 10.5pt
  line_height: 1.55
headings:
  1: { size: 2.6, colour: primary-dark }
  2: { size: 1.5, colour: primary }
tables:
  width: full
  lines: rows
  header: { fill: primary-light, colour: primary-dark }
```

A design that extends another changes only what it sets. One that extends itself, also through others, is an error.

| Setting       | Holds                                                                                                                                                                                         |
| ------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `above_title` | `left`, `middle` and `right`, as in a header, on the title's block of colour if it has one                                                                                                    |
| `colours`     | `quiet` for text that matters less, `line` and `soft`, a background                                                                                                                           |
| `page`        | `paper` and `margin`, for formats with pages                                                                                                                                                  |
| `body`        | `size`, `line_height`, `space` between paragraphs, `align` (`start` or `justify`), `indent` from where headings start, and `lead`, a paragraph right after the title: its `size` and `colour` |
| `headings`    | By level, from 1 to 6: `size`, `weight` (`regular` or `bold`), `italic`, `colour`, `align` (`start` or `center`), `letter_spacing`, `above`, `below`, `fill`, `line_above`, `line_below`      |
| `subtitle`    | `size`, `weight`, `italic`, `colour`, `above` and `below`. On the title's block of colour it has the colour of the title                                                                      |
| `tables`      | `width` (`auto` or `full`), `align`, `lines` (`all`, `rows`, `ends` or `none`), `line`, `header` with `fill`, `colour` and `line`, and `stripes`                                              |
| `boxes`       | `colour` of notes and plain boxes, `bar`, `border`, `tint`, `title_fill` and `radius`                                                                                                         |
| `quotes`      | `size`, `weight`, `italic`, `colour`, `bar` and `indent`                                                                                                                                      |
| `code`        | `fill`, `border` (`all`, `ends` or `none`), `line` and `radius`                                                                                                                               |
| `captions`    | `size`, `weight`, `italic`, `colour` and `align` (`start` or `center`), also of the pictures that have one. That of a table is where the table is                                             |

- **Lengths** such as `10.5pt` are in `mm`, `cm`, `in` or `pt`. Other sizes and spaces are multiples of the size of text.
- **A line** has a `width` and a `colour`.
- **On small paper** the title is smaller, so that at least nine of its letters' heights fit across a line, and a cover starts higher up. So neither fills more than its page.
- The title is the heading of level 1. A combined document's title looks the same.

## Colours

A colour is `#rrggbb`, one for each of `light` and `dark`, or a name:

- `primary`, `secondary`, `accent`, `text`, `quiet`, `line` or `soft`, or `page` for that of the page itself
- one of the first three with `-light`, a tint for backgrounds, or `-dark`, a shade for text

Without a value, `text`, `quiet` and `line` are what md-export has by itself, and another name counts as a setting that is left out. **The rest follows from the colours**, also those of dark mode:

- **Text is always readable**, with a contrast of at least 4.5 to 1. On a block of colour, it is black or white if the design's own
  is not. On the page, one that is too light is made darker, and in dark mode the other way round.
  Links on a block have the colour of the text there, and marked text and keys that of the text of the document.
- **Blocks and lines keep the exact colour**, but for lines that nobody could see in dark mode, and for those around boxes.
- The page itself is white, or nearly black in dark mode, as Word does not print a colour by default.

## Ours

| Name        | Look                                                                                                       |
| ----------- | ---------------------------------------------------------------------------------------------------------- |
| `plain`     | The default. It sets nothing but which options there are, so each format has its own look                  |
| `modern`    | Sans-serif, a large title and first paragraph, indigo, tinted backgrounds with round corners               |
| `bold`      | Sans-serif, the title in white on a block of colour, headers of tables alike, square outlined boxes, green |
| `formal`    | Serif, justified, navy, a title in the middle, tables with lines above and below only                      |
| `compact`   | Small sans-serif text, little space, narrow margins, teal, striped tables                                  |
| `swiss`     | Bold sans-serif, a very large title, heavy lines above headings, text set in from them, one red            |
| `datasheet` | Small sans-serif, white headings on black bars, tables with every line, yellow titles on notes             |

They are files like any other, use only fonts that md-export has, and no code knows them by name.

## Numbers of headings

With `numbered_headings: true`, headings have numbers such as `1.2`.

- **The title has none.** That is the heading of level 1, if there is only one. With several, as in most combined documents, they
  are numbered too, and numbers go on from one file to the next.
- One that skips a level counts as if it did not, so that no number has a zero. Headings in quotes and boxes count, those in
  notes do not.
- **A link that names a heading** has its number too: any whose text is that of the heading, and all in a list of contents. Links in
  headings have none.
- **The core puts them there** as text, after all transforms, so every renderer has the same. Names for links stay as they were. A
  renderer that draws `numbers` gets them in `data` instead. Word does, so that its own numbering keeps them right when
  somebody edits the document. But
  Word has only one number or bullet for a line, so if a heading starts beside a bullet, all numbers are text there.

## Around the document

```yaml
logo: { file: logo.svg, alt: Acme, height: 9mm }
header: { left: "{logo}", right: "{authors}", bar: { width: 5pt, colour: primary } }
footer: { left: "{title}", right: "{page} / {pages}" }
cover: true
```

- **Header and footer** have a text for `left`, `middle` and `right`, where left is where lines start. They can also have a `size`, `weight` and
  `colour`, a `line` between them and the page, and a `bar` at the edge of the paper. What they do not set is that of the design.
- **`{{name}}`** is the value of a [variable](configuration.md#variables), the document's own ones included. With an empty one, it is a field with nothing to say.
- **Fields** are `{title}`, `{subtitle}`, `{authors}`, `{date}`, `{page}`, `{pages}` and `{logo}`. Another one is an error. The title is that of the front matter or job, or
  the heading that is the title. The date is only there if the front matter or job has one, in words for English and else as `2026-12-28`.
- **A field with nothing to say** takes the text beside it along, up to a separator such as `·`. So `{title} · {authors}` is only the title if there are no
  authors. A long name is cut in a header, never on the page.
- **Page numbers**: with a footer, or a page number in the header, the format adds none of its own. If its option `page_numbers` is false,
  there are none at all.
- **Dates** are in UTC, as those of files are.
- **The logo** is an SVG, PNG, JPEG, GIF or WebP in the folder of the design or config that names it, never outside, and never from the network. An SVG is
  cleaned as those of documents are. It has a place in the header of all our designs, and shows as soon as there is one. The margin grows if it needs to.
- **The cover** has the logo, title, authors and date, and no header or footer. Its page counts. The title moves there from the document. Without a title,
  authors and logo, there is none.
- **Without pages**, in HTML and an image of the whole document, the header is once at the start, the footer once at the end, and a cover is
  the start. There are no page numbers, and nothing is said twice right below itself.
- **The core makes the cover** and what is above the title of nodes that every renderer draws. Renderers get the header and footer
  as `header` and `footer` of the request, ready to draw, and may ignore them.

## Diagrams and charts

- **The core makes the colours for pictures**, `pictures`, so that every plugin has the same and none has to make sure that people can see or read them: for things that differ, for the rest, for what is wrong, and for text and lines. Each comes with a darker one for thin lines, two backgrounds that text is readable on, and black or white for text on it.
- **Those for things that differ** are those in `charts`, or else the design's main colours, darker if they are too pale to be seen on paper. It adds more, up to eight, each the one
  that differs most from those before it for people who see all colours and for those who are red-green colour-blind. A design that sets no `primary`, `secondary`, `accent` or `charts` has none, so diagrams and charts look as they do without it.
- **Mermaid and charts draw with them**, and get nothing that plugins of others do not. They mix some for steps in between, as others can. Mermaid has no setting for the colours of a Sankey diagram, which keeps its own.
- **What is set by hand wins**: options, then the diagram or chart itself. One that names a theme, or whose type has one in the options, gets none of the design's colours, as they would be mixed with that of the theme.
- **Pictures are made for a light page**, and have one behind them in the dark.

## What plugins get

The core reads and checks the design, follows `extends`, works out every colour, and sends the result to every plugin as
[`design`](plugins.md). Each colour is one for light and one for dark, ready to use. What is left out is up to the plugin, and
without a design there is no `design`. A plugin may ignore it.

So that any design works with any plugin, whoever made them:

- **Plugins are never told which design it is**, and none of ours has code for one.
- **A setting is only added if it describes a part that any document can have**, never to suit one design.
- **What the core can do, plugins need not:** numbers of headings, covers, and colours that can be read.

An option can take its value from the design, unless the user sets it. The manifest says which: `design: { font: body_font }`.
A plugin then reads the option, and not that part of `design`.
