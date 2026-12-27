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

| Setting                          | Meaning                                                                                                                                      |
| -------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| `contract`                       | `1`                                                                                                                                          |
| `name`                           | The name to use in the config                                                                                                                |
| `kind`                           | `transform` or `renderer`                                                                                                                    |
| `runtime` and `main`             | `bun`, and the script to run in it                                                                                                           |
| `command`                        | Or a program and its arguments, such as `[python3, plugin.py]`. One with a `/` is relative to the plugin                                     |
| `match`                          | For a transform: a list of node types, each a `type` and, for code, a `lang`                                                                 |
| `syntax`                         | For a transform: `[math]` also reads `$…$` and `$$…$$` as `inlineMath` and `math` nodes                                                      |
| `format`                         | For a renderer: its format and file extension, such as `epub`                                                                                |
| `combined`                       | For a renderer: `false` if it cannot [combine documents](../jobs.md#combined-documents)                                                      |
| `images`                         | For a renderer: `[image/gif, image/webp]`, or one of them, to get those as they are. Otherwise they become PNG. Needs md-export 2.1 or later |
| `defaults`                       | The options it accepts, with their defaults. An empty table accepts anything                                                                 |
| `required`                       | Names of options that have no default                                                                                                        |
| `sample`                         | Markdown that `md-export plugins check` converts                                                                                             |
| `downloads`                      | [Archives](#downloads) to add when it is installed from Git                                                                                  |
| `enabled`, `priority`, `timeout` | Its defaults for [those settings](../config.md#settings)                                                                                     |

The program runs in the plugin's folder, without a shell, and with the time zone UTC. It is stopped when its time is up.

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
- **Replacements must fit** where the node was: blocks for a block, and inline nodes within a line. They are never HTML.
- **All matches come in one request.** Without any, the plugin is not started. Of matches inside each other, only the outermost
  comes, and the plugin handles those within.
- **A request with no nodes** only checks the options. Report a bad one as
  `{ "option": "ending", "message": "must not be empty" }`.
- **`match: [{ type: root }]`** gives the whole document, to be replaced by one `root`.
- **Boxes** are `containerDirective` nodes, named `note`, `tip`, `important`, `warning` or `caution`, with an optional
  `title` in their `attributes`. Every renderer draws them. One named `details` can be opened and closed, `open` in its `attributes`
  says how it starts, and its first node is what always shows if its `data` has `directiveLabel`.
- **`data`** on a node holds what Markdown can't say. You can ignore all of it, but keep it on a node that you change:
  `width` and `height` of an image, in pixels, or `{ "percent": 50 }` for the width; `headless` on a table whose first row is not a header;
  `align` on a paragraph, heading, table or cell; `style` on text, a list of `sub`, `sup`, `kbd` and `mark`; and
  `names`, a list of the places that start at the node, which links can lead to as they do to headings, or `endNames` for those after the last line of `code`.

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

## Renderers

A request has `kind: "render"` and these, besides `contract`, `date` and `options`:

| Field      | Holds                                                                                |
| ---------- | ------------------------------------------------------------------------------------ |
| `format`   | The format to write                                                                  |
| `document` | The finished document, as mdast                                                      |
| `metadata` | Its `title`, `authors` and `lang`                                                    |
| `assets`   | Every picture, by the name after `asset:`. SVG, PNG or JPEG, and what `images` lists |
| `parts`    | For combined documents, where each starts                                            |
| `fonts`    | Each file of the [fonts](#fonts) that the config names, if any                       |

The response has `output`, the file in base64, or `errors`. For a file for each page, it has `pages`, a list of them in base64,
instead of `output`. That needs md-export 1.3 or later. Either can come with `warnings`.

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
