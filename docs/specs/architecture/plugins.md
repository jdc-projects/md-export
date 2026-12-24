# Plugins

| Kind          | Receives                             | Returns                      | Built in |
| ------------- | ------------------------------------ | ---------------------------- | -------- |
| **Transform** | The nodes it declares an interest in | Replacement nodes and images | Mermaid  |
| **Renderer**  | The finished document and its images | The output file              | PDF      |

Built-in plugins are called directly, with their manifests compiled in. External plugins are separate
programs, in any language, that exchange the same messages as JSON.

## Transform flow

```mermaid
sequenceDiagram
  participant Core
  participant Transform
  participant Renderer
  loop Each transform, in configured order
    Core->>Core: Find matching nodes, give each an ID
    Core->>Transform: Matching nodes
    Transform-->>Core: Replacements and images, by ID
    Core->>Core: Validate and swap into the tree
  end
  Core->>Renderer: Finished document and images
```

- **Matching** is by node type and, for code blocks, language. Of nested matches, only the outermost
  is sent. Nodes carry their mdast `position`.
- **Matching `root`** sends the whole document, for features such as a table of contents or custom
  inline syntax. It must be replaced by exactly one `root`.
- **Replacements** are standard mdast nodes, valid where the original was: blocks for a block, inline
  for inline. Renderers therefore know nothing about transforms.
- **Each transform runs once**, sees the results of those before it, and gets all its matches in one
  request. With no matches it does not run.
- **Two transforms claiming the same code block language** is a config error; disable the built-in
  one to replace it.
- **A configured renderer replaces the built-in one** for its format. Two configured for one format
  is a config error.

## Images

- Transforms return self-contained SVG (no CSS variables, scripts or external references) or PNG.
- A name in a response's own `assets` refers to that asset, and the core makes it unique. Any other
  name must be one already in the nodes the plugin received, and is kept. A response may not redefine
  a name it received.
- Before rendering, the core loads the document's own images too and turns reference-style images into
  ordinary ones, so every image a renderer sees is
  `asset:<name>`, in SVG, PNG or JPEG. Every renderer supports all three.
- An image URL starting `asset:` in the source Markdown is an error.

## Manifest

An external plugin is a directory containing `md-export-plugin.toml`:

```toml
contract = 1
name = "plantuml"
kind = "transform"
command = ["node", "plugin.js"]
sample = "sample.md"                  # optional: converted by `plugins check`

[[match]]
type = "code"
lang = "plantuml"

[defaults]
theme = "default"
```

A renderer has `format = "docx"` instead of `[[match]]`. The command runs in the plugin's directory,
without a shell. A program given with a path separator is relative to that directory; otherwise it is
found on `PATH`. On Windows, anything but an `.exe` needs its extension. A plugin brings its own
runtime or uses an installed one; a missing one is reported by name.

### Defaults

`[defaults]` lists every option the plugin accepts, with its default. The user's options are merged
over it, table by table, and the result is sent as `options`. An option it does not list is an error.
Inside a table that is empty by default, anything is accepted, for settings passed on to another tool.

## Mermaid

The built-in transform runs Mermaid's own published bundle in an embedded JavaScript engine that has no
file or network access, and limits on time and memory.

| Option   | Default     | Meaning                                       |
| -------- | ----------- | --------------------------------------------- |
| `theme`  | `"default"` | Mermaid theme                                 |
| `look`   | `"classic"` | Mermaid look                                  |
| `config` | `{}`        | Any other Mermaid setting, passed on as it is |

- A diagram's own front matter and directives win over these, as Mermaid intends.
- Settings the output depends on are fixed and cannot be changed by config or diagram: no CSS variables,
  and text measured from the embedded fonts.
- The bundle is pinned as an npm dependency, for updates, and embedded when the binary is built.

## Messages

One JSON request on stdin, one JSON response on stdout, both UTF-8. Logs go to stderr. A non-zero
exit, invalid response or timeout fails the plugin.

```json
{
  "contract": 1,
  "kind": "transform",
  "options": {},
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

Every requested ID appears in exactly one of `replacements` or `errors`. Errors and warnings may give
a `line` in the Markdown file; otherwise the core uses the node's position. Replacements without a
position inherit the original node's. Warnings need no ID.

A render request has `kind: "render"`, `format`, `options`, `document` (the tree) and `assets`. Its
response has `output` (base64) or `errors` without IDs, and `warnings`.

## Versioning

`contract` is a whole number. Additions that old plugins can ignore keep it; anything else raises it.
The core states which versions it supports and refuses others by name. JSON Schemas for each version
are generated from the Rust types and published with each release.
