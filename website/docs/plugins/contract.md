---
description: The manifest, requests and responses that md-export and its plugins use, for those who write a plugin.
---

# Plugin contract

What md-export and a plugin say to each other. This is version 1. Something that would break a plugin gets a new
version, and md-export refuses versions it does not know.
[JSON Schemas](https://github.com/jdc-projects/md-export/tree/trunk/crates/md-export-contract/schemas/1) of every message
come with each [release](https://github.com/jdc-projects/md-export/releases/latest).

## The manifest

One file in the plugin's folder: `md-export-plugin.yaml`, `md-export-plugin.yml` or `md-export-plugin.toml`.

| Setting                          | Meaning                                                                                                                                          |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `contract`                       | `1`                                                                                                                                              |
| `name`                           | The name to use in the config                                                                                                                    |
| `kind`                           | `transform` or `renderer`                                                                                                                        |
| `runtime` and `main`             | `bun`, and the script to run in it                                                                                                               |
| `command`                        | Or a program and its arguments, such as `[python3, plugin.py]`. One with a `/` is relative to the plugin                                         |
| `match`                          | For a transform: a list of node types, each a `type` and, for code, a `lang`                                                                     |
| `reuse`                          | `true` if it takes [several documents](#several-documents), one after another, which is much faster. Versions before 2.9 refuse a plugin with it |
| `syntax`                         | For a transform: `[math]` also reads `$…$` and `$$…$$` as `inlineMath` and `math` nodes                                                          |
| `format`                         | For a renderer: its format and file extension, such as `epub`                                                                                    |
| `combined`                       | For a renderer: `false` if it cannot [combine documents](../jobs.md#combined-documents)                                                          |
| `images`                         | For a renderer: `[image/gif, image/webp]`, or one of them, to get those as they are. Otherwise they become PNG. Needs md-export 2.1 or later     |
| `draws`                          | For a renderer: the [parts](#parts) it draws, by default `[box]`. Needs md-export 2.4 or later                                                   |
| `design`                         | Options that [follow the design](#designs), unless the user sets them. Needs md-export 2.5 or later                                              |
| `defaults`                       | The options it accepts, with their defaults. An empty table accepts anything                                                                     |
| `required`                       | Names of options that have no default                                                                                                            |
| `sample`                         | Markdown that `md-export plugins check` converts                                                                                                 |
| `downloads`                      | [Archives](#downloads) to add when it is installed from Git                                                                                      |
| `enabled`, `priority`, `timeout` | Its defaults for [those settings](../config.md#settings)                                                                                         |

The program runs in the plugin's folder, without a shell, and with the time zone UTC. It is stopped when its time is up.

### Several documents

With `reuse: true`, the program gets a request for each document, one after another, and need not be started for each. Without it, it gets one request, and its input then ends.

- **Each request is one line** of JSON, and so must each answer be. Write it out at once, as md-export waits for it. Nothing else may go to standard output.
- **Answer each line when it comes.** A program that first reads all of its input waits for an end that only comes later, and so runs into its time limit.
- **End when the input does.** md-export also stops the program once it has no more documents.
- **Several may run at the same time**, each with documents of its own, and md-export may end one and start another at any time between two documents.
- **The time limit** is for each request.
- **If it crashes or its answer is not valid**, md-export starts a new one. One that has answered before is then asked the same again in a new process, so that an error is always about the document that it is shown for.

### Downloads

Each has a `url`, and optionally the archive's `sha256`. The names are `linux-arm64`, `linux-x64`, `macos-arm64`, `macos-x64`,
`windows-arm64` and `windows-x64`, or `any` for all that are not listed.

- The archive is a `.zip`, `.tar.gz` or `.tgz`, and is unpacked over the plugin's folder. The manifest stays that of the repository.
- It must have the same owner as the repository, such as `github.com/someone`. Somebody who trusts only the one repository can't use downloads from another.
- A release of a private GitHub repository can't be downloaded this way. Keep the files in the repository instead.
- Without `sha256`, md-export remembers the first archive in the user's lock file, and refuses another at the same address.
  So never replace one that you have published.
- No scripts are run to install or build a plugin.

## Transforms

```json
{
  "contract": 1,
  "kind": "transform",
  "date": "2026-01-31T09:00:00Z",
  "options": { "ending": "!" },
  "nodes": [{ "id": "n1", "node": { "type": "code", "lang": "shout", "value": "hello" } }]
}
```

```json
{
  "contract": 1,
  "replacements": [
    {
      "id": "n1",
      "nodes": [
        {
          "type": "paragraph",
          "children": [{ "type": "image", "url": "asset:hello", "alt": "HELLO" }]
        }
      ]
    }
  ],
  "assets": { "hello": { "type": "image/svg+xml", "data": "<base64>" } },
  "errors": [],
  "warnings": []
}
```

- **Each `id` needs an answer:** in `replacements`, or in `errors` with a `message`.
- **A `line` in an error or warning is one of the document**, not of the node. Work it out from the node's `position`, which every
  node has in mdast's form, or leave it out to use the line the node starts on.
- **An answer that is not valid**, such as an `inlineCode` without a `value`, stops the conversion, also with `on_error: warn`. So check what a document gives you.
- **Names that md-export does not know** in `data` or `look`, such as `color`, are ignored without a word, as a later version may have them.
- **Replacements must fit** where the node was: blocks for a block, and inline nodes within a line. They are never HTML.
- **The text of a node has no control characters**, other than tabs and line breaks. md-export leaves them out of what you get and of what you answer. Only a [file](#other-files) that you ask for as `text` is as it is.
- **All matches come in one request.** Without any, the plugin is not started. Of matches inside each other, only the outermost
  comes, and the plugin handles those within.
- **A request with no nodes** only checks the options. Report a bad one as
  `{ "option": "ending", "message": "must not be empty" }`.
- **`match: [{ type: root }]`** gives the whole document, to be replaced by one `root`.
- **[Parts](#parts)**, such as boxes, work in every format.
- **`data`** on a node holds what Markdown can't say. You can ignore all of it, but keep it on a node that you change:
  `width` and `height` of an image, in pixels, or `{ "percent": 50 }` for the width; `headless` on a table whose first row is not a header;
  `align` on a paragraph, heading, table or cell; `style` on text, a list of `sub`, `sup`, `kbd` and `mark`;
  `id`, [the name of a heading](#links-to-headings); and `names`, a list of the places that start at the node, which links can lead to as they do to headings, or `endNames` for those after the last line of `code`.
  The [parts](#parts) have more.

### Parts

Markdown has no boxes, so md-export adds parts that a transform can build with. You write each once, and it works in every format. They need
md-export 2.4 or later, except for boxes without a `look`.

A box:

```json
{
  "type": "containerDirective",
  "name": "recipe",
  "attributes": { "title": "Pancakes" },
  "data": { "look": { "accent": { "light": "#0f766e", "dark": "#5eead4" } } },
  "children": [{ "type": "paragraph", "children": [{ "type": "text", "value": "Serves four." }] }]
}
```

- **`children`** can be any blocks, also other boxes. The `title` can be left out.
- **`name`** is up to you. Word names the style of the box after it.
- **`look`** has up to three colours: `accent` for the bar at the side, the title and a light background, `fill` for another background, and `border` for a line around the box.
  It has only what you give it. Without a `look`, the box is grey, with a bar.

A colour is one of these:

| Colour                                      | Meaning                                                                                  |
| ------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `"#0f766e"`                                 | The same on a light and a dark page                                                      |
| `{ "light": "#f0fdfa", "dark": "#042f2e" }` | One for each. Give a `fill` both, or nobody can read the light text of a dark page on it |
| `"text"`, `"quiet"`, `"link"` or `"line"`   | The document's own colour of text, of less important text, of links or of lines          |

A list with a marker of its own:

```json
{
  "type": "list",
  "data": { "marker": "✓" },
  "children": [
    {
      "type": "listItem",
      "children": [{ "type": "paragraph", "children": [{ "type": "text", "value": "Done" }] }]
    }
  ]
}
```

- **`marker`** is up to 8 characters, instead of the bullet or number. An empty one, `""`, draws nothing. It is only for show, and some formats may leave it out, so don't let a year or number be there alone.
- **On a box**, it stands beside the title or the first line, and there is no box. So a box has a `look` or a `marker`, not both.

Two boxes beside each other:

```json
{
  "type": "containerDirective",
  "name": "cards",
  "data": { "columns": [1, 2] },
  "children": [
    {
      "type": "containerDirective",
      "name": "card",
      "attributes": { "title": "A third of the width" },
      "data": { "look": { "border": "line" } },
      "children": [{ "type": "paragraph", "children": [{ "type": "text", "value": "One" }] }]
    },
    {
      "type": "containerDirective",
      "name": "card",
      "attributes": { "title": "Two thirds" },
      "data": { "look": { "border": "line" } },
      "children": [{ "type": "paragraph", "children": [{ "type": "text", "value": "Two" }] }]
    }
  ]
}
```

- **`columns`** has the share of the width that each gets, from 0.1 to 100, for up to 12. Each of the `children` is in one, and after the last column comes a next row. To have more than one
  node in a column, put them in a box with an empty `marker`.
- **Any block can be in a column**, also other columns, up to 4 in each other. A width in per cent, such as that of a picture, is of the column.
- **Boxes in a row** are as tall as the tallest, and a row stays on one page, unless it is almost as tall as that.
- **On a narrow screen**, HTML puts the columns below each other.
- **Many columns are for short things**, such as numbers. A list, quote or table needs more room.
- **Nothing is drawn around columns**, unless the same node has a `title`, `look` or `marker`: then it is a box with columns in it. The name of a callout, such as `note`, gives them a look too.

A large figure, and a badge beside it:

```json
{
  "type": "paragraph",
  "children": [
    { "type": "text", "value": "42%", "data": { "look": { "size": 2.5, "colour": "link" } } },
    { "type": "text", "value": " " },
    {
      "type": "text",
      "value": "new",
      "data": { "look": { "fill": "#0f766e", "colour": "#ffffff" } }
    }
  ]
}
```

- **`look`** of `text` and `inlineCode` can have a `colour`, a `size` from 0.25 to 8 times that of the text around it, and a `fill`, which makes it a badge. Put a space between two badges. Lists of contents show headings without it.

Where a block goes, in its `data`:

- **`"newPage": true`** starts a page, for a block that is not in another. In HTML it does so when printed, and one long PNG has no pages. An empty paragraph with it, which is what a [page break](../markdown.md#page-breaks-and-wide-pages) is, has the next block do so.
- **`"landscape": true`** puts a block that is not in another on a page on its side, such as a wide table. On an empty paragraph, it is for all blocks after that, until an empty paragraph with `false`. A renderer gets `true` on each such block, and `newPage` on the first block and on the first one after them.
- **`"space": 2`** adds space before the block, here twice the size of text, up to 40 times. What is directly in a column has none, nor has what starts beside a marker or bullet.
- **`"group": true`** on a box keeps all of it on one page, unless it is almost as tall as that. Without a `title` or `look`, nothing is drawn around it.

The number of the page that a link leads to, with dots before it, as in a table of contents:

```json
{
  "type": "paragraph",
  "children": [
    {
      "type": "link",
      "url": "#next-steps",
      "children": [{ "type": "text", "value": "Next steps" }]
    },
    { "type": "text", "value": "", "data": { "filler": true } },
    { "type": "link", "url": "#next-steps", "children": [], "data": { "page": true } }
  ]
}
```

- **`"page": true`** on a link to a place in the document shows the page number instead of the link's text. Where there are no pages, such as in HTML, it is an ordinary link with its
  text, or nothing if it has none. Write a text that makes sense there too, such as "below".
- **`"filler": true`** on a `text` draws dots up to the end of the line, and what follows them is there. Leave its `value` empty, as only formats without pages show it.
- **`"caption": true`** on a paragraph makes it the caption of what is in the same `containerDirective`, such as a picture. Give that box no title, look, marker or columns. md-export puts the caption above a table and below anything else. Needs md-export 2.7 or later, and is an ordinary paragraph before.
- **`"count": { "of": "figure" }`** on a `text` puts the next number of that kind at its end: "Figure " becomes "Figure 3". Add `"byChapter": true` for numbers such as 2.1. md-export counts, also across the files of a combined document. Digits at the end of the text are taken for an earlier number, and replaced. Everything of one kind needs the same `byChapter`. Needs md-export 2.7 or later.
- **`"label": true`** on a `text` in a link makes it say what such a text says, such as "Figure 3", if the link leads to the caption or to what that is of.
- **In Word**, page numbers show once Word updates them.

A `role` in `data` is a hint that a format can do more with. There are four. `contents` on a list of links to headings makes it a table of contents of Word's own, and a `nav` in HTML.
`captions` on a list of links to all captions of one kind does the same for those in Word.
With `collapsible`, a reader of the HTML can open and close the box, and `"open": true` in its `attributes`
has it start open. What always shows is its `title`, or its first node if the `data` of that has `"directiveLabel": true`.

With `subtitle`, a paragraph right after the title is as far from it as the design says, and has Word's style for one. md-export makes it from the [front matter](../front-matter.md), with its look in the text.

Boxes named `note`, `tip`, `important`, `warning`, `caution` and `details`, without a `look` or `marker`, look like [callouts](callouts.md) and `<details>`.

### Links to headings

Every heading has the name that links lead to it by, from md-export 2.4, so you need not work it out. Only those in a [file that you ask for](#other-files) get theirs after your plugin.

```json
{
  "type": "heading",
  "depth": 2,
  "data": { "id": "next-steps" },
  "children": [{ "type": "text", "value": "Next steps" }]
}
```

A link to it is a `link` with the `url` `#next-steps`.

- **A heading keeps its name**, also if a plugin changes its text. Links to the new text work too, unless something else has that name. Links to one that you replace lead to what you put there.
- **A heading that you add** needs no `id`: it gets the next free name after your plugin, such as `setup-1`. To link to it yourself, put `"names": ["my-plugin:setup"]` in its `data`, and link to `#my-plugin:setup`.
- **A renderer** gets each name only once, also in a combined document.

### Pictures

`assets` are SVG or PNG, in base64. An SVG must not use scripts or CSS variables, which are not checked for, and what it
would load is removed. One that belongs in a line
of text, such as a formula, has `"inline": { "height": 1.21, "depth": 0.345 }`: its height, and how much of that is below the
line, in ems.

### Other files

A plugin asks for files, rather than read them itself, so that a document can only reach what it may. Respond with only:

```json
{ "contract": 1, "needs": [{ "path": "parts/intro.md", "as": "mdast" }] }
```

The same request comes again with `files` added:
`{ "parts/intro.md": { "mdast": { "type": "root", "children": [] } } }`, or an `error` for one that could not be read. `as` is
`text` or `mdast`. Paths start from the main document. A plugin may ask up to 10 times.

If a document becomes several formats, a transform is usually asked only once for them all, so answer the same request in the same way each time.

## Renderers

A request has `kind: "render"` and these, besides `contract`, `date` and `options`:

| Field          | Holds                                                                                                                                                                                                                              |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `format`       | The format to write                                                                                                                                                                                                                |
| `document`     | The finished document, as mdast                                                                                                                                                                                                    |
| `metadata`     | Its `title`, `authors` and `lang`                                                                                                                                                                                                  |
| `assets`       | Every picture, by the name after `asset:`. SVG, PNG or JPEG, and what `images` lists. Large ones have [fewer pixels](../markdown.md#images) than their files, so draw a picture as large as `width` and `height` in its `data` say |
| `parts`        | For combined documents, where each starts                                                                                                                                                                                          |
| `fonts`        | Each file of the [fonts](#fonts) that the config names, if any                                                                                                                                                                     |
| `code_colours` | The colours that `lines` of [code](#renderers) are in, if there are any: each is `{ "light": "#c12b3a", "dark": "#ff7b72" }`                                                                                                       |

Draw the nodes of ordinary Markdown, and every word is there. They are:

- **Blocks:** `paragraph`, `heading`, `blockquote`, `list` with `listItem`, `table` with `tableRow` and `tableCell`, `code`, `thematicBreak`, and `footnoteDefinition`, which can be anywhere. A renderer gets those at the end of the document, in the order of their numbers, and only those that something refers to.
- **In a line:** `text`, `emphasis`, `strong`, `delete`, `inlineCode`, `link`, `image`, `break` and `footnoteReference`.

HTML, formulas and links with a reference have become these before you get them. For the [parts](#parts), the manifest says which you draw:

- **`draws: []`**: md-export turns boxes into quotes that start with the title, and what has a marker into ordinary nodes. What is in columns comes one after the other. You can ignore all that is left in `data`.
- **`draws: [box]`**, or nothing: you get boxes as they are. You can ignore `look`, `marker` and `role`. Values are checked before you get them.
- **`page` in `draws`**: you get links with `page`, and text with `filler`. Without it, they are ordinary links, and the dots are left out.
- **`captions` in `draws`**: you get a [caption](../markdown.md#captions) as a paragraph with `caption`, in a `containerDirective` that has nothing else to draw. Without it, it is an ordinary paragraph.
- **`numbers` in `draws`**: if the [design](#designs) numbers headings, you get each number in its `data`, such as `"number": "1.2"`, to draw as you like. Without it, the text of the heading starts with it. In links, it is always text. Needs md-export 2.5 or later.
- **`code` in `draws`**: you get `code` in a language that md-export [knows](../markdown.md#colours-of-code) with `lines` in its `data`: a list for each line, of pieces such as `{ "text": "let", "colour": 6, "bold": true }`, which can also be `italic` or `underline`. `colour` is where the colour is in `code_colours` of the request, from 0. So you need no syntaxes of your own. All pieces together are the `value`. Needs md-export 2.9 or later.
- **Any `draws`**, also an empty one: a [combined document](../jobs.md#combined-documents) comes with its list of contents, as the first node, so don't make one. Its depth is your option `contents_depth`, if you have one, or else 3. If you have an option `contents`, `true` gives you the list for a single document too. Without `draws`, you make the list yourself, as before md-export 2.4.
- **`draws: [box, columns]`**: you get columns too, as a `containerDirective` whose `data` has `columns` and which has nothing else to draw. Without `columns`, what is in them comes one after the other.

The response has `output`, the file in base64, or `errors`. For a file for each page, it has `pages`, a list of them in base64,
instead of `output`. That needs md-export 1.3 or later. Either can come with `warnings`.

### Designs

If the user chose a [design](../designs.md), each request to a transform or renderer has it in `design`. You can ignore it. It needs md-export 2.5 or later.

```json
{
  "colours": {
    "primary": "#00703c",
    "secondary": "#00703c",
    "accent": "#00703c",
    "text": { "light": "#111111", "dark": "#f0f0f0" },
    "link": { "light": "#00703c", "dark": "#4da878" }
  },
  "heading_font": "Arimo",
  "body_font": "Arimo",
  "body": { "size": 10.5, "line_height": 1.55 },
  "headings": { "1": { "size": 3, "fill": "#00703c", "colour": "#ffffff" } }
}
```

- **It has the [settings of a `design.yaml`](../designs.md#settings)**, ready to use: each colour is one that text can be read in, or one for a light and one for a dark page, and lengths are in points.
- **`colours`** also has `link`. For a diagram, chart or other picture, use [`pictures`](#colours-for-pictures) instead.
- **Anything can be missing.** Then do as you would without a design.
- **`header` and `footer`** are beside `design` in the request to a renderer: lists of pieces for `left`, `middle` and `right`, each a `text`, a `page` (`number` or `count`) or an `image`, and how they look. If there is a
  `footer`, leave out page numbers of your own. If the first node has the role `cover` in its `data`, its page has neither. If it has that or `title`, do not draw the title of a combined document yourself.
- **You are not told which design it is**, so that your plugin works with every one, also those that people make themselves.
- **Options can follow it**, with `design: { font: body_font }` in the manifest. The option then has the design's value, unless the user sets it. It can be `body_font`, `heading_font`,
  `code_font`, `size`, `paper` or `margin`, and must be in `defaults`. Read the option and not that part of `design`, so that what the user sets wins.

#### Colours for pictures

A picture has a light page behind it, so its colours are ready for that. `pictures` is there if the design has colours of its own. This one has more in `series`, which are left out here:

```json
{
  "series": [
    {
      "colour": "#ffd400",
      "clear": "#ad9000",
      "pale": "#fffbe6",
      "fill": "#ffec8c",
      "on": "#000000"
    }
  ],
  "main": {
    "colour": "#ad9000",
    "clear": "#ad9000",
    "pale": "#f7f4e6",
    "fill": "#dacd8c",
    "on": "#000000"
  },
  "alert": {
    "colour": "#e5484d",
    "clear": "#e5484d",
    "pale": "#fceded",
    "fill": "#f3adaf",
    "on": "#000000"
  },
  "text": "#1f2328",
  "quiet": "#59636e",
  "line": "#d1d9e0",
  "soft": "#faf8f0"
}
```

- **`series`** is for things that differ, such as the bars of a chart: up to eight colours that people who are colour-blind can tell apart too. Those that the user listed come first, as they are, and can be more. **`main`** is for the rest, and
  **`alert`** for what is wrong or urgent.
- **Each has what goes with it:** `clear` for thin lines and outlines, `pale` and `fill` as backgrounds for `text`, and `on` for text on `colour` itself. The text can always be read, and `clear` always seen, but `colour` may be as pale as the user likes.
- **`pale` and `fill` are close to each other**, so give shapes that have them an outline or a name. Do not let `alert` say anything by its colour alone, as some people cannot tell it from green.
- **`quiet`** is for less important text, also on `soft`, **`line`** for lines between things, and **`soft`** a background for a part of the picture.

In a plugin, that is all there is to it:

```ts
const { series } = request.design?.pictures ?? USUAL;
bars.map((bar, at) => {
  const { colour, clear } = series[at % series.length];
  return rect(bar, { fill: colour, stroke: clear });
});
```

`USUAL` has your own colours, for when there is no design or it has none. To get steps between two colours, such as for a heatmap, mix `main.pale` and `main.colour`.

### Fonts

Each of `fonts` is one style of a font [from Google Fonts](../fonts.md#from-google-fonts), for an option of yours to name:

```json
{
  "family": "Inter",
  "weight": 400,
  "style": "normal",
  "licence": "OFL-1.1",
  "path": "/home/me/.local/share/md-export-fonts/inter-ffc6f81322d1d0c1/400-normal.ttf"
}
```

- **There are up to four for each font**, as near as it has to regular, bold, italic and bold italic. `style` is `normal` or `italic`.
- **`path` is a TrueType file** that is there to be read. If `path` is missing, only your options are being checked, and the font is
  not installed yet: accept its name.
- **`licence`** may be missing, if it is not known. Its text is in `licence.txt` beside the file. Look at what it allows before you put the font in
  what you write.
- A plugin can leave `fonts` alone. It needs md-export 2.1 or later.
