# System architecture

```mermaid
flowchart LR
  md([Markdown]) --> parse[Parse] --> transform[Transforms, in order] --> render[Renderer] --> out([PDF or other])
  transform <--> mermaid[Mermaid]
  transform <--> ext[Other transforms]
  render <--> html[HTML]
  render <--> pdf[PDF]
  render <--> png[PNG]
  render <--> word[Word]
  render <--> extr[Other renderers]
```

Every stage works on one document tree, mdast (the Markdown syntax tree format), plus the
images it refers to. Transforms and renderers are separate programs that follow the
[plugin contract](plugins.md). The core names none of them, ours included.

## Components

A Cargo workspace, `plugins/` and `designs/`:

| Part                   | Responsibility                                                                                                                                                                    |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `md-export-contract`   | Document tree, manifest, plugin messages, and their JSON Schemas and TypeScript types; no other logic                                                                             |
| `md-export-core`       | Pipeline, parsing, config, designs, jobs and running plugins                                                                                                                      |
| `md-export-install`    | Installing plugins and designs from Git repositories, and fonts from Google Fonts. It has all code that uses the network, also for [upgrades](../operations/releases.md#upgrades) |
| `md-export`            | CLI: arguments, files, finding the config, terminal output and exit codes only                                                                                                    |
| `md-export-text`       | The embedded fonts, and measuring and placing text, for our plugins                                                                                                               |
| `md-export-text-addon` | The measuring and placing of `md-export-text`, for plugins that Bun runs                                                                                                          |
| `md-export-render`     | What our renderers share: their messages, and where links lead                                                                                                                    |
| `md-export-html`       | The HTML renderer                                                                                                                                                                 |
| `md-export-typst`      | The PDF and PNG renderers, which share the layout, and what the Word renderer needs before it writes                                                                              |
| `plugins/`             | The default config, each of our manifests, and the plugins in TypeScript                                                                                                          |
| `designs/`             | Our designs, each a `design.yaml`                                                                                                                                                 |
| `md-export-tests`      | Black-box tests of the binary; depends on none of the others                                                                                                                      |

The core takes a document, a config, a date and a way to load files, and returns bytes and warnings.
It never prints, exits or reads arguments. It uses the environment only to pass it on to plugins, and the clock only
to enforce time limits, so a server can call it as the CLI does.
`md-export-typst` closes stdout to everything but its response, as Typst's SVG library prints there for some emoji.

## Installation

A release is one folder, in which programs end in `.exe` on Windows:

```text
LICENSE-APACHE
LICENSE-MIT
docs.html
designs/
licences/
md-export
runtimes/bun
runtimes/bunfig.toml

plugins/defaults.yaml
plugins/<name>/
plugins/shared/
```

On Windows this may be the folder of the [global config](configuration.md#precedence) too, so an upgrade or removal leaves
that file alone.

Its parts are found beside the real `md-export` program, following links to it, and never through the
current directory or `PATH`.

### Self-contained

md-export brings what it needs, and starts no programs but its own and those of plugins. Prefer a library, or a program that
ships in the archive, to one that the user must have. The exceptions, and why:

| Exception                               | Why                                                                                                                                             |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| The install scripts use system programs | There is no md-export yet, and those programs come with nearly every system                                                                     |
| `md-export docs` starts a browser       | Only the system knows which one. It uses the system's own command by its full path where there is one, and says where the page is if that fails |
| A plugin may need programs of its own   | Its author decides. The plugins in this repository need none                                                                                    |
| Linux archives need glibc               | md-export and its Bun are built for it, and nearly every system has it                                                                          |

### Install scripts

`install.sh` (macOS and Linux) and `install.ps1` (Windows) install a release for the current user, and running one again
upgrades it. They need no administrator and ask nothing.

| System          | Root                                                                         | On `PATH`                                        |
| --------------- | ---------------------------------------------------------------------------- | ------------------------------------------------ |
| macOS and Linux | `$XDG_DATA_HOME/md-export` if absolute, otherwise `~/.local/share/md-export` | The link `~/.local/bin/md-export`                |
| Windows         | `%LOCALAPPDATA%\Programs\md-export`                                          | Its junction `current`, in the user's own `PATH` |

The root holds each release folder under its version, and the file `installed-by-script`, whose content is the version of
this layout. It never holds config, trust or the user's plugins.

- The new version is downloaded inside the root, checked against its checksum and run once before anything switches to
  it. Any failure before that leaves the old one working.
- Only one runs at a time; a second stops, changing nothing.
- Old versions are deleted afterwards. Windows keeps one that is running, whole, until the next time.
- They stop, changing nothing, on an unsupported system, or if md-export is installed any other way, so there are never
  two.
- They use the root only if it is empty or has the mark, and delete from it only what they made.
- They never edit a shell's profile, but say which line to add.
- They download over HTTPS only, redirects included. `MD_EXPORT_VERSION` chooses the version, and `MD_EXPORT_RELEASES`
  another address, `https://` or `file://`.

## Technology

| Concern             | Choice                                                                                          |
| ------------------- | ----------------------------------------------------------------------------------------------- |
| Language            | Rust, latest stable; TypeScript for our plugins that run in Bun, the scripts and the website    |
| Markdown            | `comrak`, converted to mdast                                                                    |
| GIF and WebP images | `image`, as Typst uses, and `gif`, as `image` uses                                              |
| HTML in Markdown    | `html5ever`, which follows the HTML standard                                                    |
| PDF and PNG         | Typst, as a library, in a program of its own that both share                                    |
| HTML                | Our own                                                                                         |
| Colours of code     | `syntect` with `two-face`, as Typst uses, and `typst-syntax` for Typst's own language           |
| Word                | `docx` in Bun, on what `md-export-typst` prepares: checked options, and pictures as SVG and PNG |
| Mermaid             | Official Mermaid in Bun, with a Rust add-on (`napi`) for text                                   |
| Charts              | Vega-Lite in Bun, with the interpreter of Vega, which runs no code of a chart                   |
| Maths               | MathJax in Bun                                                                                  |
| CLI                 | `clap`                                                                                          |
| Config              | YAML (`serde-saphyr`) or TOML (`toml`)                                                          |
| Jobs                | `glob` for patterns, `zip` for archives                                                         |
| JSON, schemas       | `serde`, `schemars`                                                                             |
| Logs                | `tracing`                                                                                       |
| Git                 | `gix`, so that no `git` is needed                                                               |
| HTTPS               | `reqwest` with `rustls`, and the system's certificates                                          |

## Document handling

| Case                     | Behaviour                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Local images             | SVG, PNG, JPEG, GIF or WebP, by what is in the file, inside the image root: the document's directory (the current one for stdin), or `--image-root`. [Files that plugins ask for](plugins.md#files) follow the same rule. Symbolic links are resolved before checking. Missing or outside is an error                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| GIF and WebP             | Read by the core, which gives a [renderer](plugins.md#images) PNG unless it takes them. Of one that moves, PDF and PNG show the first picture, and HTML all. A damaged file, or one over 100 million pixels, is an error in every format                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| Remote images            | Never fetched; replaced by a link, with a warning. Includes any URL and Windows network paths. Other local image types are treated the same                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| References inside an SVG | Never loaded; removed by the core, with a warning                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| HTML                     | Becomes the nodes that Markdown makes, by the [rules below](#html-in-markdown)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Links                    | A `#heading` link matches GitHub's heading names, or a [place that HTML names](#html-in-markdown): exactly, or else in lower case, as on GitHub. Between files of their own it must match exactly, as each is converted without reading the others. Of two with the same name, it leads to the first, as in a browser. One that leads nowhere, is empty or is over 8,000 bytes becomes plain text, with a warning. So does one to elsewhere unless its address starts with `http:`, `https:`, `mailto:`, `tel:`, `sms:`, `ftp:`, `irc:`, `xmpp:` or no kind at all, as others could run code or start a program                                                                                                                                                 |
| Tables                   | More than 100 columns is an error                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Long words               | Anything too wide for its column or page is broken wherever it must be, without adding characters to copied text                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Image size               | A pixel is 0.75pt in every format, as in a browser, whatever the file says of how many it has to the inch. Shrunk to fit the page width and 85% of its height. HTML may ask for [another](#html-in-markdown). An SVG that lacks a side, or has it in per cent, gets it from the core: by the shape of its `viewBox`, or as large as that if it lacks both. So does one without the namespaces that it needs. Without a `viewBox`, a PDF or Word file shows all that is drawn, and a browser its 300 by 150 pixels                                                                                                                                                                                                                                               |
| Large pictures           | The core gives a PNG or JPEG no more pixels than [`picture_resolution`](configuration.md) for each inch of its widest place in the document, and its nodes the size it had, so that every renderer draws it as large as before. A place is at most as wide as the text of an A4 page, which may be [on its side](#page-breaks), whatever the renderer. The picture is turned as its file says and keeps its colour profile and transparency; a photo in a PNG becomes a JPEG. It stays as it is if that would lose something, as with an animation, colours for a printer or other unusual ones, if it is less than a fifth too wide, or if it would take more than 800 MB of memory, which is also the limit for all that a run makes smaller at the same time |
| Footnotes                | One that nothing in the text leads to is left out, with a warning, and so is one with the name of an earlier one. Each that the text refers to is followed by those that only it leads to, so that on paper a note is on the page that leads to it. The core puts them at the end of the document in that order, and every format numbers them so                                                                                                                                                                                                                                                                                                                                                                                                               |
| Nesting                  | More than 28 levels is an error, or 29 once transformed. A list and its items count as two, a caption adds one to what it is of, and a footnote adds to the depth of its reference                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| Front matter             | `title`, `subtitle`, `author` or `authors`, `date` and `lang` become document metadata, and `variables` are [its own values](configuration.md#variables). `author` and `authors` mean the same, so both with names are an error. An author is a name, or a table with a `name`, or else a `key`, as other tools have them. Other fields are ignored: `design`, `on_error` and `plugins` with a warning, and the rest, which are for other tools, without                                                                                                                                                                                                                                                                                                        |
| Fonts                    | In a PDF, embedded for text (Libertinus Serif), code (DejaVu Sans Mono), diagrams (Arimo) and emoji (Noto Color Emoji). [Fonts from Google Fonts](configuration.md#fonts-from-google-fonts) can replace that for text, and fill in missing characters. System fonts do so after them, with a warning, or are used when the config names one. A character no font has is drawn as a box, with a warning naming it. Placeholder fonts that draw boxes are never used                                                                                                                                                                                                                                                                                              |
| Creation date            | Front matter `date`, then `SOURCE_DATE_EPOCH`, then now; the front end passes the last two to the core                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| Control characters       | Left out by the core in every format, also from what plugins give, but for tabs and line breaks. One that is a space, such as a form feed, becomes one, and in the address of a link they are percent-encoded, but for the name of a place in the document                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Text in the document     | Always passed to Typst as data, never as Typst source, and escaped in HTML                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

### Subtitle

`subtitle` in the front matter, or in a [combined job](configuration.md#combined-documents), is a line right below the title, on a [cover](designs.md) too. The core makes it, so it is the same in every
format and in those of other plugins: a paragraph with its look in the text, and a [`role`](plugins.md#parts) for its spacing. It is not a heading, so it has no number and is not in contents or bookmarks. The title is the level 1 heading with
the words of `title`, or else the first. Without one, the core puts `title` above the subtitle.

### Captions

A picture, code block or table has a caption from one of these. A line counts more than the others, with a warning about what it replaces, and a title less:

1. A paragraph right after it that starts with `: `, as Pandoc has for tables. After anything else, or with a backslash before the colon, such a paragraph is text.
2. `figcaption` in a `figure`, or `caption` in a `table`.
3. The title of a picture that is alone in its paragraph. One within text is a tooltip in HTML, and left out elsewhere, with a warning.

It is above a table and below all else, on the same page unless that has no room for both, and closer to that than to what comes next. Whatever a transform makes of the code block has
the caption then. Programs that read aloud connect both: in HTML by `figure`, in a PDF by its tags. Word has a style for captions. How it travels is in the
[contract](plugins.md#parts).

### Page breaks

`<!-- page break -->` between two blocks starts a page. `<!-- landscape -->` puts what comes after it on pages on their side, until `<!-- portrait -->`. Capital letters and spaces do not matter. A comment is what other Markdown programs hide, and the words say what it does. They need no plugin,
as nobody writes these comments for another reason.

- Until all transforms have run each is an empty paragraph with [`newPage` or `landscape`](plugins.md#parts), as the block after it may be replaced. Then the blocks get that. No transform gets it as a match, only in a `root`.
- Before the first block and after the last, none starts a page, unless a title from front matter comes before the first. Each part of a [combined document](configuration.md#combined-documents) starts one anyway, which is upright.
- A cover, or what a design puts above the title, is on a page turned as that of the first block.
- Anywhere else, such as in a list or a line of text, they are left out, with a warning. One from a plugin has none, as nobody wrote it in the document.
- In a block of HTML, which goes on to the next empty line, one that has a line of its own counts too.

### HTML in Markdown

HTML is read as GitHub reads it: the elements of the document and those that its Markdown becomes go through one parser, which
follows the HTML standard. So an element may start in one piece of HTML and end in another, with Markdown between, and broken HTML gives
what a browser shows. The result is ordinary [nodes](plugins.md#nodes), made before any transform runs.

| HTML                                                                                                                                             | Becomes                                                                                                                                                                |
| ------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `h1` to `h6`, `p`, `br`, `hr`, `blockquote`, `ul`, `ol`, `li`, `pre`, `table`, `a`, `b`, `strong`, `i`, `em`, `s`, `strike`, `del`, `code`, `tt` | What Markdown makes. `start` of a list and `lang` of `pre` count. `cite`, `dfn` and `var` are italic, and `samp` is code                                               |
| `sub`, `sup`, `kbd`, `mark`                                                                                                                      | Text lower, higher, as a key, or marked. A key has no other styles in it                                                                                               |
| `details`, `summary`                                                                                                                             | A part that a reader can open and close in HTML, first as `open` says, and that prints whole. In a PDF, Word file or image it is always open. A link into one opens it |
| `align` of `p`, `div`, headings, `table`, `tr`, `td` and `th`                                                                                    | Text and images at the left, centre or right, in Markdown inside too, but not in lists. For a `table`, where it goes                                                   |
| `div`, `span`, `section` and others that look no different                                                                                       | What is in them                                                                                                                                                        |
| `img`                                                                                                                                            | An image, of the `width` and `height` it asks for, in pixels, or for the width in per cent. With one of them it keeps its shape                                        |
| `id` of any element, `name` of `a`                                                                                                               | A place that links can lead to, in the document and from others of its job                                                                                             |
| `figcaption` in `figure`, `caption` in `table`                                                                                                   | Its [caption](#captions)                                                                                                                                               |
| `picture`                                                                                                                                        | Its `img`                                                                                                                                                              |
| `script`, `style`, `iframe`, `noembed`, `noframes`, `template`                                                                                   | Nothing, with a warning                                                                                                                                                |
| Comments                                                                                                                                         | Nothing, but for [page breaks](#page-breaks)                                                                                                                           |
| `<?php …?>`, `<![CDATA[…]]>` and `<!…>`                                                                                                          | Nothing, with a warning                                                                                                                                                |
| Any other                                                                                                                                        | What is in it, with a warning                                                                                                                                          |

- **No words are lost without a warning.** What is hidden, such as a script that never ends, takes nothing after the block it is in.
- **A place is where the next thing is drawn**: what the element becomes, or else what comes after it, in its line or in
  the next block. At the end of a line it is what is before, at the end of the document the last thing drawn, and anywhere in a heading,
  the heading. In HTML the `id` stays as it is, so
  that links from other files work, unless the page needs it itself.
- **Nothing of the HTML is passed on as it is**, and any attribute that is not above, or a link's or image's, is ignored. Links and images follow the same rules as Markdown's.
- **A cell or heading holds only text in lines**, as in Markdown. A list, quote, code block, table or `details` in one becomes lines of text, with a warning. That is before any transform, so a diagram in one stays code.
- **A table without a header** has none. Merged cells become single ones, with a warning, and leave the others empty.
- **Limits:** more than 200 elements inside each other, or 500,000 empty cells in a table, is an error. Both could otherwise take
  hours or all memory.
