# Plugins

| Kind          | Receives                             | Returns                      | Ours                                                                               |
| ------------- | ------------------------------------ | ---------------------------- | ---------------------------------------------------------------------------------- |
| **Transform** | The nodes it declares an interest in | Replacement nodes and images | Mermaid, callouts, charts, maths, includes, tables, contents, numbering, emoji, qr |
| **Renderer**  | The finished document and its images | The output file              | HTML, PDF, PNG, Word                                                               |

Every plugin is a separate program, in any language, that exchanges JSON with the core. Ours have no special route:
the [default config](configuration.md#default-config) lists them.

## Transform flow

```mermaid
sequenceDiagram
  participant Core
  participant Transform
  participant Renderer
  loop Each transform, by priority
    Core->>Core: Find matching nodes, give each an ID
    Core->>Transform: Matching nodes
    Transform-->>Core: Replacements and images, by ID
    Core->>Core: Validate and swap into the tree
  end
  Core->>Renderer: Finished document and images
```

- **Matching** is by node type and, for code blocks, language, in any case. Of nested matches, only the outermost
  is sent; the plugin handles any inside it. Nodes carry their mdast `position`.
- **Matching `root`** sends the whole document, for features such as a table of contents or custom
  inline syntax. It must be replaced by exactly one `root`.
- **Replacements** are [nodes](#nodes) valid where the original was: blocks for a block, inline
  for inline, and never `html`. Renderers therefore know nothing about transforms.
- **What replacements leave out** is filled in as mdast means it: an ordered list without `start` begins at 1, and
  short table rows get empty cells.
- **What no renderer could draw** is an error that names the plugin: a heading depth outside 1 to 6, a table or row with
  nothing in it, a reference without its footnote, or a document that is then [too deep or wide](overview.md#document-handling).
- **Each transform runs once**, apart from [asking for files](#files), sees the results of those before it, and gets all its matches in one
  request. In a conversion it does not run without matches.
- **Order, and what happens when two plugins want the same thing**, follow their
  [priority](configuration.md). An include plugin sets a high one in its manifest, so that what it brings in is transformed too.

## Nodes

Every renderer supports the nodes of CommonMark and GFM. What else a document can hold are [parts](#parts), which any transform can use, and which the core
turns into those nodes for a renderer that does not draw them.

What mdast has no place for is in a node's `data`. All of it is optional, and a plugin may ignore what it does not know: the words are
the same without it. It never holds words, so nothing is lost. New parts of a document are added there, not as new types of node, which would need a new
version of the contract.

The text of a node has no [control characters](overview.md#document-handling) when a transform or renderer gets it. A [file](#files) asked for as `text` is as it is.

| `data`                          | On                                     | Means                                                                                                                                               |
| ------------------------------- | -------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| `file`                          | Any                                    | The [file](#files) it is from, if not the main document                                                                                             |
| `width`, `height`               | Images                                 | The size to draw it at, in pixels. A width may be `{ "percent": 50 }` of the space. With one of them, it keeps its shape                            |
| `headless`                      | Tables                                 | The first row is not a header                                                                                                                       |
| `align`                         | Paragraphs, headings, tables and cells | `left`, `center` or `right`. A cell has it only if it differs from its column. `code` and `math` have it for what replaces them, not for themselves |
| `style`                         | `text`, `inlineCode`                   | A list of `sub`, `sup`, `kbd` and `mark`, the outermost first. Each node with `kbd` is a key of its own                                             |
| `directiveLabel`                | First child of a box                   | It is what always shows of one that a reader can open and close, as in mdast's own directives                                                       |
| `look`                          | Boxes, `text`, `inlineCode`            | Its [colours](#parts), and the size of text                                                                                                         |
| `marker`                        | Lists, boxes                           | What is [beside it](#parts)                                                                                                                         |
| `newPage`, `landscape`, `space` | Blocks                                 | [Where it starts](#parts)                                                                                                                           |
| `group`                         | Boxes                                  | It stays [on one page](#parts)                                                                                                                      |
| `columns`                       | Boxes                                  | [Beside each other](#parts), with these shares of the width                                                                                         |
| `caption`                       | Paragraphs in a box                    | It is [the caption](#parts) of what else is in the box                                                                                              |
| `page`                          | Links                                  | It shows [the number of the page](#parts) it leads to                                                                                               |
| `filler`                        | `text`                                 | [Dots](#parts) to the end of the line                                                                                                               |
| `count`                         | `text`                                 | The core puts [a number](#parts) at its end                                                                                                         |
| `label`                         | `text` in a link                       | It says [what the caption it leads to is called](#parts)                                                                                            |
| `role`                          | Any                                    | A [hint](#parts) of what it is for                                                                                                                  |
| `names`                         | Any                                    | The [places](overview.md#html-in-markdown) that start here, as the document wrote them: a list, as there may be several                             |
| `endNames`                      | `code`                                 | Those that start after its last line, such as "bottom" at the end of a document                                                                     |
| `id`                            | Headings                               | The name that [links](#names-of-headings) lead to it by                                                                                             |
| `number`                        | Headings                               | Its [number](designs.md#numbers-of-headings), for a renderer that draws `numbers`                                                                   |
| `lines`                         | `code`                                 | What it says, in [pieces of one look](#parts), for a renderer that draws `code`                                                                     |

A transform that changes a node should keep its `data`. A new one without a position gets the original's `file`, and text
also its `style`, as what is around a node in Markdown stays too. For the same reason, what replaces a node that has
`align` gets that, except lists and labels, and so do the columns of a table that have none. The first of what replaces
a node also gets all `names` in that node which are not in the replacement, so that links still lead there, and the end of the last gets
the `endNames`. If nothing replaces it, what comes next gets them, or else what is before. So it is with a paragraph that has `names`
but nothing in it, which is not drawn: a file for an include that holds only places has one. A table that loses all its rows is not drawn either, and `endNames` on
anything but code count as `names` of the last thing in it. A name is at most 7,999 bytes.

#### Names of headings

The core gives every heading its `id`, so that nobody else has to know GitHub's rules: a link to `#next-steps` leads to the heading whose `id` is `next-steps`. A heading keeps the first name it gets, so a link leads to
the heading that it was made for:

- The document's own headings get theirs before any transform runs, from what the document says, with the source of formulas.
- One that a transform adds gets the next free name after that transform, such as `setup-1`, also if it is above the other. So do those of an included file, which have none while a transform asks for it.
- One that a transform changes keeps its name. If it comes back without its `data`, the core finds it by its text and its place in the document, or else by one of them. It may also have moved to where another was.
- Links to the text that a heading has in the end lead to it too, unless something else has that name, as a transform may number headings and link to those.
- Links to one that is replaced lead to the first of what replaces it, unless the transform gives its name to another in `names`. If nothing replaces it, they become plain text, with a warning.
- A name that a transform makes up is ignored, and of two that are the same, the first keeps it.
- In a [combined document](configuration.md#combined-documents), the names are those of the whole, from the text that headings have in the end.

A renderer lets a link lead to a name as to a heading. The name may be in the very link that leads there. Of two that are the same, in `names` or of a heading, the first in the document
counts. Names can hold anything, so it must escape them and keep them apart from its own. A renderer that does not know `names` loses
only the link.

### Parts

A part says something that documents have, such as a box, and not who made it. Transforms build with them, so that nobody has to write anything for one format,
and no renderer has to know a transform.

- **A box** is a `containerDirective`, from mdast's directive extension. `attributes.title` is its heading, as plain text; without one, none is drawn. Its `name`
  is up to the plugin: Word calls the style after it.
- **`look`** has its colours: `accent` for the bar at its side, its title and, lightly, its background, `fill` for the background, and `border` for a line around it.
  It has nothing that its look does not say. Without a look, or with an empty one, it is a plain grey box.
- **`marker`** is what stands beside a box, instead of the box, or beside each item of a list, instead of its bullet or number. It is up to 8 characters. Empty, there is nothing and
  no space for it, except that a list in another is further in.
  A task has its check box instead. It is for show: a renderer may leave it out, and programs that read aloud do not say it, so it must not be all that says something.
- **`columns`** puts what is in a box beside each other, in up to 12 columns with these shares of the width, such as `[1, 2]`, and goes on in a next row. They have no box around them, unless there
  is a title, look or marker too. The core then makes a box with columns in it, so a renderer has only one of both to draw. Footnotes in one take no column.
  - Boxes in a row are as tall as the tallest, and a row stays on one page, unless it is almost as tall as that.
  - What is in a column fits its width. Columns can be in columns, up to 4 in each other, as Typst fails beyond some depth. On a screen narrower than 34rem, HTML puts them below each other.
- **`look` of `text` and `inlineCode`** has `colour`, `size`, from 0.25 to 8 times that of the text around it, and `fill`, a background with some space beside it, as a badge has. Lists of contents leave it out.
- **Flow** is for blocks. Each renderer follows what it has pages for, and the core removes it where it cannot be, so that none has to know.
  - `newPage` starts a page. It is only for a block that is in no other, and means nothing in one long PNG, nor in HTML until that is printed. On an empty paragraph, it is for the next block, as a [page break](overview.md#page-breaks) in a document is.
  - `landscape` puts a block that is in no other on a page on its side. On an empty paragraph it is for all blocks after that, until one says `false`. After the last transform the core gives `true` to every such block, and `newPage`
    to the first of them and the first after them, so that a renderer that does not know `landscape` still starts pages there. Paper that is wide anyway is not turned. In Word, blocks beside each other with the same are a section.
  - `space` is extra space before the block, up to 40 times the size of text. What is directly in a column, or starts beside a marker or bullet, has none.
  - `group` on a box keeps it on one page, unless it is almost as tall as that. With no title or look, nothing is drawn around it: the core gives it an empty marker. One with a marker of its own becomes a group around that.
- **`caption`** on a paragraph in a box says that it is the caption of what else is there: a picture, code, a table or anything else. Such a box has no title, look, marker or columns, and nothing is drawn around it.
  - The core makes one of each [caption in a document](overview.md#captions), before transforms, which then replace only what the caption is of. A transform can make them too.
  - After the last transform the core leaves one in each box, first if a table is, and else last, gives it and its picture the side they are on, and makes ordinary paragraphs of all others. So a renderer only has to draw what it gets.
- **`count`** on `text`, such as `{ "of": "figure" }`, puts the next number of that kind at its end, after what it says. `of` is up to 20 lowercase letters. With `byChapter`, numbers start again in each chapter and
  have its number before them, as in `2.1`. Chapters are the headings that the [design would number](designs.md#numbers-of-headings) with one number. Footnotes come after all else, in [their order](overview.md#document-handling) and with the chapter of the first reference to each; those that nothing refers to have no numbers. Digits at the end of the text are taken for an earlier number. All of one kind need the same `byChapter`, as Word counts by kind.
- **`label`** on `text` in a link makes it say what the text with a `count` does, such as "Figure 2", if the link leads to the caption, to what that is of, or to anything in either. If it leads elsewhere, the text stays, and without one the core warns.
  - The core fills in both after each transform, and again at the end, so that numbers go on across the files of a [combined document](configuration.md#combined-documents). A renderer finds text that is right, and need not know either.
  - Word counts by itself: they are its fields `SEQ` and `REF`.
- **`page`** on a link to a place in the document shows the number of the page it leads to instead of its text, where there are pages. Elsewhere it is an ordinary link, or nothing if it has no text.
- **`filler`** on `text` is dots that push what follows to the end of the line, where there are pages. Its own text, usually none, is for where there are not.
- **`role`** is a hint, and a document must be right without it. One that is not known means nothing. With `contents`, a list of links to headings is a table of contents of Word's own, and a `nav` in HTML. With `captions`, a list of links to all captions of one kind is one of Word's own. With `collapsible`, HTML lets a reader open and close the box, and `attributes.open`
  says whether it is open at first. The core gives `cover` to the first node of a cover, and `title` to that of a title with something above or below it, and `subtitle` to the paragraph that is the [subtitle](overview.md#subtitle). A renderer then draws no title of its own for a combined document.
- **A colour** is `#rrggbb`, or `{ "light": "#0969da", "dark": "#6cb6ff" }` for one on a light page and one on a dark one, or a name of the document's own: `text`, `quiet`, `link` or `line`.
  Paper is always light.
- **The core checks them.** A wrong value is an error that names the plugin, so no renderer has to check any. A look or marker on a node that cannot have it means nothing, as a plugin may
  make something else of a box and keep its `data`.

A renderer lists what it draws in its [manifest](#manifest), as `draws: [box, columns]`. For one that leaves out `columns` or `box`, the core puts what is in columns one after the other. For one that leaves out `box`, it also makes a quote of a box that starts with its title, or, if it has a marker,
puts what is in it in its place. So every word is there, and links still lead there. For one that leaves out `page`, it makes ordinary links of those with `page`, and leaves out dots. For one that leaves out `numbers`, the [numbers of headings](designs.md#numbers-of-headings) are text. For one that leaves out `captions`, they are ordinary paragraphs. For one that leaves out `code`, code has no `lines`. Without `draws`, a renderer gets boxes, as it did before it could say so. It may ignore
`look`, `marker`, `role` and flow, and draw every box the same.

**Code is coloured once**, by the core, for each renderer that draws `code`. Preparing the syntax of a language takes far longer than colouring most code with it, and several renderers may run
at once. The core gives a block of code whose language it knows `lines`: a list for each line, of pieces with their `text`, where their `colour` is in `code_colours` of the request, and whether they are `bold`, `italic` or `underline`. Each
colour is one for light and one for dark. Any `lines` that a plugin made are left out. The syntaxes are those of Typst, and Typst's own parser for its language.

**Names of boxes** once said how they look: `note`, `tip`, `important`, `warning` and `caution` have their colours, and `details` can be opened and closed. Plugins may rely on it, so after the last transform the core gives a
box with one of these names, and no look or marker, what the name stands for: an accent, or the marker `▼` and the role `collapsible`. It is the only place that knows them. `<details>` and our
callouts are boxes with these names, as anyone's can be.

**What is added to the contract** follows three rules, so that every plugin can do what ours can:

- Nothing is added for the sake of one plugin.
- Every addition is in the public docs, and is tested with a transform and a renderer that are not ours.
- No renderer names a plugin or what it makes, except in a role that it can do without.

A transform can ask the parser for optional syntax with `syntax: [math]` in its manifest. While it is
enabled, `$...$` and `$$...$$` become mdast's `inlineMath` and `math` nodes, for it to match and
replace. `$$...$$` within a line of text is `inlineMath` too, and one never closed gives a warning. After the last transform the core turns any left, such as those with errors, into `inlineCode` and
`code`, so renderers never see them. Otherwise `$` is ordinary text.

## Files

Transforms do not look for files themselves: they ask, and the core reads. This keeps one rule for what a
document may reach, the [image root](overview.md#document-handling), and saves each plugin from
writing it again.

- Instead of anything else, a response to nodes may hold `needs`, such as
  `[{ "path": "parts/intro.md", "as": "mdast" }]`. The core runs the transform again with the same request
  plus `files`, holding every file so far:
  `{ "parts/intro.md": { "mdast": { "type": "root", "children": [] } } }`.
- Each key is the path as the plugin wrote it. Its value holds `text` (UTF-8), `mdast` or both, as asked
  for, or an `error` message if the file is missing, not allowed or unreadable, for the plugin to report
  against its node. Text that cannot be parsed as Markdown has both, if both forms were asked for.
- `mdast` is the file parsed as the main document is, optional syntax included, and made safe to insert:
  front matter removed, reference-style links and images made ordinary, footnote names made unique,
  relative links and image paths (but not `#heading` links) adjusted to the main document, and every node
  marked with its path in `data.file`. Front matter must be YAML settings, but their values are not checked. Warnings name the file.
- Paths are relative to the main document, so a plugin resolves those it finds in an included file itself.
  It also reports files that include each other.
- A transform may ask up to 10 times in one conversion; after that it fails. `timeout` covers all of it.

## Images

- Transforms return SVG or PNG, which must be what its `type` says. SVG must not use CSS variables or scripts. The core removes anything an
  SVG would load, with a warning: only `#fragment` and `data:` references stay, checked inside embedded
  SVGs too. Links are kept.
- A name in a response's own `assets` refers to that asset, and the core makes it unique. Any other
  name must be one already in the nodes the plugin received, and is kept. A response may not redefine
  a name it received.
- Before rendering, the core loads the document's own images too and turns reference-style images into
  ordinary ones, so every image a renderer sees is
  `asset:<name>`, in SVG, PNG or JPEG. Every renderer supports all three.
- GIF and WebP files become PNG: the whole first picture of one that moves, turned as its metadata says, and with its colour profile. A renderer that
  takes them as they are has `images: [image/gif, image/webp]`, or one of the two, in its manifest. One that has to be turned is still PNG.
- An asset sized to the text around it, such as a formula, carries
  `"inline": { "height": 1.21, "depth": 0.345 }`: its full height, and how much of that is below the
  baseline, in ems of that text. Its width follows. An image alone in a paragraph is then in the middle, as a formula of its own is.
  One that is too wide or tall for the page shrinks, and its alternative text counts in the link name of a heading.
  Without it the image sits on the baseline at its own size.
- A renderer gets large pictures [made smaller](overview.md#document-handling), perhaps a JPEG in place of a PNG. `width` and `height` in their `data` then say how large to draw them.
- An image URL starting `asset:` in the source Markdown is an error.

## Manifest

A plugin is a directory containing one manifest, in YAML or TOML: `md-export-plugin.yaml`,
`md-export-plugin.yml` or `md-export-plugin.toml`. It is read by the [same rules](configuration.md#formats) as the config, and more than one is an error. The examples here are in YAML:

```yaml
contract: 1
name: plantuml
kind: transform
command: [node, plugin.js]
sample: sample.md # optional: Markdown that `plugins check` converts
match:
  - type: code
    lang: plantuml
defaults:
  theme: default
```

- `enabled: false` leaves the plugin off until the config turns it on. `priority` and `timeout` set its defaults for
  [those settings](configuration.md).
- **`sample`** is converted by the plugin alone, without other transforms. A transform's result goes to the renderer with the
  highest priority that works, or the sample is skipped if none does. Any error fails the check, whatever `on_error` says,
  as does a sample with nothing the plugin matches. The files it uses must be in the plugin's directory.
- A renderer has `format: epub` instead of `match`. That is what `--format` takes, and the file extension, in
  lowercase letters and digits.
- **`images`** lists the types of [image](#images) that a renderer takes besides SVG, PNG and JPEG.
- **`draws`** lists the [parts](#parts) that a renderer draws, by default `[box]`, so columns are only for those that say so. One that this version does not know is ignored, as a later one may.
- **`design`** names options that take their value from the [design](designs.md#what-plugins-get), unless the user sets them.
- **`combined: false`** says that a renderer cannot draw [several documents as one](configuration.md#combined-documents).

### Starting it

A plugin has either of these:

| Setting              | Runs                                                                                                                                                                                                                             |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `runtime` and `main` | A script, in a runtime that ships with md-export: `runtime: bun` and `main: plugin.ts`.                                                                                                                                          |
| `command`            | Any program and its arguments. One given with a path separator is relative to the plugin's directory, otherwise it is found on `PATH`. On Windows, anything but an `.exe` needs its extension. A missing one is reported by name |

- **What it started is stopped with it**: when it ends or passes its time limit, and when md-export ends, even by
  Ctrl-C or being killed. They are killed, with no chance to tidy up. Windows does this with a job object. macOS and Linux use a
  process group, led by another copy of md-export, so a program started as "detached" gets away and the plugin must stop it.
- It cannot ask anything in the terminal. On macOS and Linux, trying to makes it wait until its time limit.
- It runs in the plugin's directory, without a shell, and with `TZ` set to UTC.
- **With `reuse: true`, one process takes several requests**, one after another, as starting a runtime often takes longer than the work. Each is a line of JSON, and so is each answer. Without it, a process gets
  one request and its input ends. All of ours have it, and the docs ask every author for it.
  - The core keeps processes that are free, and starts another only if none is, so each plugin has at most as many as documents that are converted at once. One ends once all documents that could need it are past it, so that it does not hold its memory while others work. Of all plugins together, 16 may wait, and then the one that has waited longest ends: each needs memory, and open files, of which macOS allows 256 by default. One ends after 200 requests, as some libraries keep a little of each.
  - One that says more than its answer gets no other request, as the rest would be taken for the next answer. In requests, U+2028 and U+2029 are escaped, as some languages end a line there.
  - A crash, an invalid answer or the time limit, which is for each request, ends that process only. If it had answered before, the request goes to a new one, within the same limit, as what it kept may be the cause. So an error
    is always that of the document it is shown for. After a time limit there is no second try.
  - Nothing that a plugin keeps may change what it says to the next. A test converts documents that leave things behind, such as macros and themes, in one process, in two orders, and each in a process of its own. All must be the same.
- Several copies of it may run at the same time, for the files of a job, so what it writes needs a name of its own.
- **A transform is not asked the same twice in a run**, such as for a document that becomes PDF and HTML: the first answer is used again. A failure is not kept, nor what goes beyond 64 MiB of requests and answers for each plugin, and nothing is for later runs.
- Bun would otherwise load settings and scripts from the directory it starts in, and install missing packages. It is given an
  empty settings file, told to do neither, and does not see `BUN_` variables. A document's directory therefore cannot
  affect a plugin that is elsewhere.
- A plugin in JavaScript or TypeScript can use all that Bun has. It comes with its other dependencies, ideally bundled into one file.
- **Ours are shipped as one file with bytecode**, `plugin.js` and `plugin.js.jsc`, which `scripts/assemble.ts` makes of their TypeScript. Otherwise Bun would translate
  it and the libraries at every start, which was most of their work for a short document. Bytecode only suits the version of Bun that made it, so a test looks that it is used: with any other, Bun
  reads the script and says nothing. The docs say how authors can do the same. MathJax is not in the file, as it loads parts of itself when a formula needs them.

### Downloads

For a plugin [from Git](configuration.md#plugins-from-git) whose repository lacks what it runs, such as compiled programs or a bundle:

```yaml
command: [./plantuml]
downloads:
  macos-arm64:
    url: https://github.com/someone/md-export-plantuml/releases/download/v1.2.0/macos-arm64.tar.gz
    sha256: 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08 # optional
```

- **Platforms** are `linux`, `macos` or `windows`, then `-arm64` or `-x64`. `any` is for those not listed, and none for this computer is an error.
- **The archive**, a `.zip`, `.tar.gz` or `.tgz`, is unpacked over the plugin's directory when it is installed. It replaces files,
  but never the manifest. `command` may run even if the archive does not say so.
- **It must be from the same trusted place** as the repository, such as the same owner.
- **Without `sha256`**, the lock file keeps the checksum of the first one, and a different one later is an error. An author who
  builds from a tag cannot have it in that tag. It shows that a file has not changed, not that it is safe.
- A plugin used by `path` ignores them.

### Defaults

`defaults` lists the options the plugin accepts, with their defaults. An option with no sensible
default is named in `required: [server]` instead, and leaving it out is a config error.

- Tables merge key by key. Any other value, arrays included, replaces the default and must have its type.
  Whole and decimal numbers count as one type.
- An option in neither list is an error. A table that is empty by default accepts anything, for settings
  passed on to another tool.
- The merged result is sent as `options`. A plugin reports a bad value as an error naming the `option`,
  which counts as a config error.

## Our plugins

A new transform of ours starts disabled, so that an upgrade changes no existing document. Mermaid is on, and so are renderers, as they only run when asked for their format.

### HTML

A Rust program that writes one file, which holds its styles and images. It adds about 2 MB to a download. Its `timeout` is 10 minutes, as the PDF's is.

| Option           | Default       | Meaning                                                                                               |
| ---------------- | ------------- | ----------------------------------------------------------------------------------------------------- |
| `theme`          | `"auto"`      | `"light"`, `"dark"`, or `"auto"` for what the reader's device prefers. Paper is always light          |
| `font`           | `"system-ui"` | Body text: a font in the config's `fonts`, one that readers have, or a generic one, such as `"serif"` |
| `width`          | `"48rem"`     | The most that text takes, in rem, em, ch, px, mm or cm, or `"none"`                                   |
| `contents`       | `false`       | Whether to list the headings first. A combined document always does                                   |
| `contents_depth` | `3`           | How many levels of headings that lists, from 1 to 6                                                   |

- **It holds no script**, and its content security policy lets nothing run or load. An SVG is an image, so nothing in one
  runs either.
- **Fonts are the reader's**, which keeps the file small, unless the config's `fonts` has the one that `font` names. The page then
  holds the characters it uses of each style it needs, under a neutral name, with the font's copyright and licence. One whose licence is not
  the OFL or Apache's goes in whole. Text in diagrams names fonts as wide as the one it was measured in.
- **In dark, pictures keep a white background**, as most are drawn for one, and formulas are inverted.
- **Footnotes are at the end**, each with a link back.

### PDF

A Rust program. Its `timeout` is 10 minutes by default, for very long documents.

| Option           | Default              | Meaning                                                                                                       |
| ---------------- | -------------------- | ------------------------------------------------------------------------------------------------------------- |
| `paper`          | `"a4"`               | Any Typst paper name, in any case                                                                             |
| `margin`         | `"20mm"`             | All four sides; must leave 10mm of the paper, and be at least 5mm for page numbers                            |
| `font`           | `"Libertinus Serif"` | Body text: an embedded font, one in the config's `fonts`, or one on this computer; an unknown one is an error |
| `font_size`      | `"11pt"`             | Body text, from 1pt to 100pt; headings scale with it                                                          |
| `page_numbers`   | `true`               | Page number and count in the footer                                                                           |
| `code_theme`     | `"light"`            | Highlighting colours: `"light"` or `"dark"`                                                                   |
| `contents_depth` | `3`                  | How many levels of headings the contents of a combined document list, from 1 to 6                             |

Lengths are in `mm`, `cm`, `in` or `pt`.

- **The file's title** is that of the metadata, or else the first heading with text, as in HTML and Word. Without either it has none.
- **It has what PDF/UA-1 asks for**, the standard for accessible PDFs, such as tags, with two exceptions: links in the header of a table
  where that is there again on another page, and letters that no font has. It does not say that it follows the standard, as that also
  depends on the document: its levels of headings, and what it says of pictures. A document that Typst cannot tag, such as one with a footnote in
  a heading that is longer than a page and in a list, becomes a PDF without tags, with a warning.
- **A picture without an alternative text is decoration**, which screen readers leave out.

**For what `font` lacks**, the embedded fonts come first, then the config's `fonts` in order, then this computer's, with a warning.
Letters come from `fonts` before the embedded font for code. A font in `fonts` wins over one of the same name on this computer. Only fonts that are used are in the PDF.

### PNG

The PDF renderer's program and layout, on one page as wide as `paper` and as tall as what is in it. It has the same options
and two more. `pages` is `"together"`, or `"separate"` for an image of each of the PDF's pages; only those have page
numbers. `scale` is how many pixels for each of CSS's, from 0.5 to 8, by default 2.

- **An image over 32,767 pixels on a side, or 100 million in all, is an error** that says what to do. Many programs open nothing
  longer, and each pixel takes 4 bytes of memory.
- **A line separates combined documents**, and their contents have no page numbers.
- **It has no transparency**, so it looks the same on any background, and it records its resolution, so programs show it at the
  size of the page.

### Word

A script with the `docx` library, for `format: docx`. `md-export-typst` works first: it checks the options, resolves links and
notes, and draws each SVG as a PNG too. So the rules and most of the work are those of the PDF, and it adds
about 0.3 MB to a download. Its `timeout` is 10 minutes.

It has the options of the [PDF](#pdf), with the same checks, except that `font` is `"Calibri"` by default and may be any font. `paper` can be no larger than 22 inches on a side, the most that Word takes.

- **Everything is what Word has for it:** its own heading, list, quote, caption and footnote styles, numbering, header rows,
  bookmarks, check boxes and document properties. A reader can restyle or edit any of it.
- **An SVG is there twice**, as it is and as a PNG for programs that cannot draw one. The PNG has two pixels for each that the document shows, where
  the picture is largest, up to 2,000 on a side. Its text becomes shapes, so that it
  looks the same without our fonts.
- **A font in the config's `fonts` that `font` names is in the file**, whole, as others may write more with it. The file calls it by the
  name inside it, which is how Word finds it. One without a regular style, or whose `fsType` does not allow it in a file to edit, is
  only named. So is any other font, and the reader's program finds one for what it lacks.
- **HTML has Word's own means:** raised and lowered text, the highlighter, the HTML Keyboard style, and the place of paragraphs and tables.
  Word has only one level of raised text, so deeper ones are smaller text in another place. A thin space keeps two keys apart,
  as Word draws one box around both. Columns are a table for each row, as Word would otherwise draw the lines of a box that starts on a new page on the page before too, with an empty column
  between two. A box in one is the cell itself, so it has its colours there and no style. `<details>` is always open, as Word folds only headings: a triangle as a bullet, and the rest indented.
- **Boxes are tables of one cell**, and so are quotes with more than text in them. Word has nothing else that can hold a
  list or a table. Each look is a table style, named after the box, such as "Callout Note", so that a reader can change all with it at once.
- **A table with more than 63 columns is an error**, as Word opens none. In narrow columns, cells have less padding and then
  smaller text, so that all of it shows.
- **A note is where the text first refers to it.** Word has one reference for each note, and none inside a note, so others are
  fields that show its number.
- **A list with the role `contents` is Word's own table of contents**, unless it is inside another block, or has anything but links to headings after it, each with only dots and its page number. Word would drop the rest when it updates the list, so that is then an ordinary list.
  It has no page numbers until Word updates it, as only Word knows its pages, and nothing asks for that when the file opens. If there are headings before it, or other documents beside its own, a bookmark from the list to the end of
  its document keeps Word to the headings between.
- **A link that Word cannot read becomes plain text**, with a warning, as Word would call the whole file broken. Its fields only number pages and notes and list headings.
- **Text in two directions** is in runs that each go one way, as Word draws a bracket or other sign by the run that it is in. `md-export-typst` finds them in the whole paragraph, by Unicode's rules.
- **The same input and date give the same bytes**: the clock is stopped, and the library's random names come from a seed.

### Mermaid

Runs Mermaid's own published script in Bun.

| Option    | Default    | Meaning                                                                                                     |
| --------- | ---------- | ----------------------------------------------------------------------------------------------------------- |
| `theme`   | `"design"` | The [colours of the design](designs.md#diagrams-and-charts), or a Mermaid theme; an unknown one is an error |
| `shadows` | `false`    | The theme's shadows around boxes, which make each box a bitmap in a PDF and slower to draw                  |
| `config`  | `{}`       | Any other Mermaid setting, passed on as it is                                                               |

- **Diagram text wins** over these, except for settings Mermaid reserves for its host.
- **Fixed settings** are applied last: no CSS variables, the creation date, UTC, and Mermaid's own
  resource limits. Setting `theme`, or any setting Mermaid reserves for its host, inside `config` is an error. A `theme` for one type of diagram, such as `config.pie.theme`, is allowed.
- **Text is measured and drawn with the embedded fonts**, whatever family a diagram or config names,
  through Mermaid's `measurer`. Rust code does the measuring, as an add-on that Bun loads, and shares its fonts and
  rules with the PDF renderer. `deterministic` stays off, since it overrides `measurer`.
- **Each run of text in the SVG names one font that covers all of it**, and has its own position where a line
  needs several. Typst's SVG library otherwise draws boxes for joined emoji, or loses the characters around them.
  Measuring uses the same runs.
- **The alternative text** is the diagram's `accTitle` and `accDescr`, or else its type.
- **Mermaid's warnings** become md-export warnings. One about `config`, such as an unknown setting, is given once. So do layouts and icon packs
  that Mermaid publishes separately: they are not included, and it falls back to simpler ones.
- **Mermaid** is pinned in an npm lockfile, for updates. A `mise` task fetches it before the build.

### Callouts

A script in Bun, disabled by default. It turns a quote whose first line is only `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`,
`[!WARNING]` or `[!CAUTION]`, in any case, into a [box](#parts) with that name, including those inside other quotes. `titles` holds the
heading of each, and an empty one draws none.

- **Without anything after that line** it stays a quote, as on GitHub.
- **An unknown type** stays a quote too, with a warning.

### Charts

Vega-Lite in Bun, disabled by default, for code blocks with the language `vega-lite`. `config` is Vega-Lite's own, for all charts.

- **A chart cannot run code:** Vega's interpreter works out its expressions. The usual way makes JavaScript of them.
- **Data files are asked for** as text, relative to the file that names them. Web addresses and images are errors, and so is
  data that Vega cannot read, which it only warns about. Links are left out.
- **A chart too large to draw is an error of its own:** more than 100,000 marks, a million made-up rows or 10,000 pixels.
- **Text is measured** with the built-in fonts, as Mermaid's is, by the add-on in `plugins/shared/`.
- **The same each time:** the clock is the document's date in UTC, and random numbers start from the same seed.
- **The alternative text** is the chart's `description`, or else its title, or else its labels.
- **Size:** it makes downloads about 0.4 MB larger.

### Includes

A script in Bun, disabled by default, with a high priority. A code block with the language `include` holds YAML: `file`, and for
code `lang`, and `lines` or `section`. Its rules are those of the [config](configuration.md#formats): plain values are text, and
repeated names, aliases and tags are errors. `plugins/shared/` reads it.

- **A block, not new syntax,** so that a document still says on GitHub what belongs there.
- **Markdown is asked for as `mdast`**, and any other file, or one with a `lang`, as text for a code block.
- **The end of a name says what else a file is**, such as a diagram for `.mmd`, so that another plugin draws it. The option `languages` adds to what is known, and the longest end counts. `lang` in the block wins.
- **Sections** lie between `ANCHOR: name` and `ANCHOR_END: name`, as in mdBook. Lines with either are left out.
- **Errors in code name its own file.** The code block is placed on the line above its first, which is line 0 for a whole file.
- **Paths are relative to the file that names them.** Files that include each other, or are more than nine deep, are errors. So is an include that brings in
  more than 20 million characters.

### Emoji

A script in Bun, disabled by default, with the package `gemoji`, which has GitHub's list. It matches `text`, so that code, and what is said of pictures, stay.

- **Its rules are GitHub's**: a name counts in the middle of a word too, and one that is not in the list stays. So do addresses, and GitHub's own pictures, which are no characters.
- **A heading keeps the name** that its text had before, as on GitHub: `#released-tada`. In a combined document it has that of its final text, as after any transform.
- **Its priority** is between that of includes and that of plugins that look at text, such as contents.

### QR codes

A script in Bun, disabled by default, with the package `uqr`. A code block with the language `qr` holds settings as for [includes](#includes): `text`, `size` and `correction`.

- **It is an SVG**, dark on white with the border of four squares that the standard asks for, on any page. The main colour of a design is used if it has a contrast of 4.5 to 1 with white.
- **What it says** is its text for screen readers, and an address is also a link.
- **Its text cannot have a comment**, as the code would lack what is after ` #` and nobody would see it. An address has other letters than those of ASCII encoded, as some readers guess them wrong.
- **Squares smaller than 0.25 mm** give a warning, and text that does not fit an error.
- **[Tests](../testing/strategy.md) read the codes** that every format shows, in each design.

### Tables

A script in Bun, disabled by default. A code block with the language `table` holds settings as for [includes](#includes): `file`,
`columns` and `separator`. It becomes an ordinary table, so any renderer can draw it.

- **CSV** is as in RFC 4180, with names in the first row, and Excel's `sep=;` line. An uneven row is an error, as a cell in the
  wrong column misleads, and so is a single column that looks like several.
- **JSON** must be a list of records. A record may lack a name, which leaves its cell empty. Columns
  keep the order of the text, and numbers the way they are written.
- **Its priority** is above that of what looks for tables, such as numbering.
- **Cells are plain text**, never Markdown. A column of nothing but numbers is aligned to the right.
- **Errors in the data** name its line, for CSV.

### Contents

A script in Bun, disabled by default. A code block with the language `contents` holds settings as for [includes](#includes), here only `depth`. It becomes a
list of links to the headings after it, made of [parts](#parts), so any plugin can make the same.

- **It matches `root`**, as it needs the headings, so once enabled it starts for every document. Its priority is between that of includes, so that it lists what they bring in, and that of maths, so that formulas in
  headings are drawn in the list too.
- **`depth` counts levels** from the largest heading after the block, not from level 1, as the title of a document is usually above the block.
- **Entries have what a heading says**, without its links, notes and looks. A picture is its alternative text there. The core's list also draws those made for a line of text, which a transform cannot tell apart.
- **One mistake leaves all blocks** as they are with `on_error: warn`, as the document is one node. The other mistakes are warnings.
- **Headings in footnotes** are not listed.

**The core lists the headings of a combined document**, and of any for a renderer whose option `contents` is `true`, from the same parts, so that every renderer has it. How deep is the renderer's option
`contents_depth`, or else 3, counted from level 1. It does so just before the renderer, so no transform sees the list. A renderer without `draws` does not get it, as it would then have two.

### Numbering

A script in Bun, disabled by default. It numbers [captions](overview.md#captions), refers to them and lists them, with `count`, `label` and links to [pages](#parts), so any plugin can do the same.

- **What has a table is a table**, and all else a figure. Its priority is below that of what makes tables, and above that of contents, so that a reference in a heading is in the list too.
- **A caption gets a name** from its words, as a heading has, with a number after it if something else has it. Any other name in the caption works too.
- **References** are links without text, or with what a reference would say, such as "Table 1", which GitHub then shows. Others keep their words. In a list they stay links of their own, so that it says what the caption says.
- **A block of code** with the language `figures` becomes a list of all captions of a kind in its document, `figures` or `tables`, wherever it is. In a combined document it has those of its own file.
- **One mistake leaves all** as it was with `on_error: warn`, as with contents.

### Maths

MathJax in Bun, disabled by default. It asks for the [syntax](#parts) `math`, and draws each formula as SVG that is
[sized to its text](#images). `macros` holds the user's own commands.

- **A formula cannot load files:** MathJax may load only the add-ons that the plugin lists, and `\mmlToken`, which can make
  links, is refused. The core checks the SVG, as it does any.
- **Nothing is cut off:** a picture includes what a formula draws outside its own box, such as with `\smash`.
- **One formula cannot stop the others:** what is too long, wide, tall or deep to draw is an error of its own.
- **Formulas are drawn in order**, so macros and labels work for those after them. A reference to any other label is an error.
- **Letters are shapes, not text**, in MathJax's font. For a character that it lacks, the PDF renderer finds one.
- **The alternative text** is the formula's source.

## Messages

One JSON request on stdin, one JSON response on stdout, both UTF-8, or [several](#starting-it), each in a line. Logs go to stderr: `-vv` shows them,
and the end of them explains a failure. A non-zero
exit, invalid response or timeout fails the plugin.

```json
{
  "contract": 1,
  "kind": "transform",
  "date": "2026-01-31T09:00:00Z",
  "options": { "theme": "default" },
  "nodes": [
    {
      "id": "n1",
      "node": { "type": "code", "lang": "plantuml", "value": "A -> B" }
    },
    {
      "id": "n2",
      "node": { "type": "code", "lang": "plantuml", "value": "A ~~ B" }
    }
  ]
}
```

(`position` is left out here for brevity.)

```json
{
  "contract": 1,
  "replacements": [
    {
      "id": "n1",
      "nodes": [
        {
          "type": "paragraph",
          "children": [{ "type": "image", "url": "asset:d1", "alt": "A to B" }]
        }
      ]
    }
  ],
  "assets": { "d1": { "type": "image/svg+xml", "data": "<base64>" } },
  "errors": [{ "id": "n2", "message": "Unknown arrow", "line": 12 }],
  "warnings": []
}
```

To check its options, as `config check` does, a transform is sent a request without nodes, and a renderer an empty document.

Every requested ID appears in exactly one of `replacements` or `errors`, unless the response holds `needs`.
A matched node the plugin has no use for is returned as it was. Errors and warnings may give
a `line`, and a `file` when it is not the node's own; otherwise the core uses the node's position and
`data.file`. Replacements without a position inherit both from the original node. Warnings need no ID. An error with
`option` instead of an ID, such as `{ "option": "theme", "message": "Unknown theme" }`, is a config error
and stops the conversion, whatever `on_error` says. One inside a table is dotted, such as `config.maxEdges`. That response need not account for the requested IDs.

`date` is the document's [creation date](overview.md#document-handling), in UTC. Plugins use it as today
and never read the clock.

A render request has `kind: "render"`, `date`, `format`, `options`, `document` (the tree), `metadata` (`title`,
`authors` and `lang`) and `assets`. It may also have [`fonts`](#fonts), and `header` and `footer`, [ready to draw](designs.md#around-the-document). Requests to transforms and renderers have [`design`](designs.md#what-plugins-get) if the user chose one. For [several documents combined](configuration.md#combined-documents), `parts` says where each starts among the children of the root, and `data.file` which one a node is from. The renderer starts each on a new page. The [contents](#contents) are the first node, if the renderer has `draws`. One without is from before that, and makes them itself. One that ignores `parts` still draws them all. Its
response has `output` (base64) or `errors` without IDs, and `warnings`.

Instead of `output`, it may have `pages`: a file in base64 for each page. md-export names them after the output, as `report-1.png`,
with zeros in front so that they sort. It writes all of them or none, and refuses to write them to stdout. It never deletes one that a
longer version left, as it could be anything else, but warns of it. A version of md-export from before `pages` says that the plugin gave no
output.

### Fonts

If the config has [`fonts`](configuration.md#fonts-from-google-fonts), a render request lists their files in `fonts`:

```json
[
  {
    "family": "Inter",
    "weight": 400,
    "style": "normal",
    "licence": "OFL-1.1",
    "path": "/home/me/.local/share/md-export-fonts/inter-ffc6f81322d1d0c1/400-normal.ttf"
  }
]
```

- **An option names one**, as `font` does in ours, and a renderer that ignores `fonts` works as before.
- **There are one to four for each family:** the closest that it has to regular, bold, italic and bold italic.
- **`licence`** is its SPDX identifier, or left out if it is not known. The text of the licence is beside the file.
- **`path`** is left out only when options are checked before the font is installed, with one entry for the family. The renderer must
  accept its name then.
- The core has checked the files against the lock file.

## Versioning

`contract` is a whole number. Additions that old plugins can ignore keep it; anything else raises it.
The core states which versions it supports and refuses others by name. [JSON Schemas](../../../crates/md-export-contract/schemas/) of the
manifest and each message are generated from the Rust types, and published with each release.
[TypeScript types](../../../crates/md-export-contract/types/) made from the schemas [check our own plugins](../testing/guardrails.md#typescript).
