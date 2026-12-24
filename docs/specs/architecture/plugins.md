# Plugins

| Kind          | Receives                             | Returns                      | Built in |
| ------------- | ------------------------------------ | ---------------------------- | -------- |
| **Transform** | The nodes it declares an interest in | Replacement nodes and images | Mermaid  |
| **Renderer**  | The finished document and its images | The output file              | PDF      |

Built-in plugins are called directly. External plugins are separate programs, in any language, that
exchange the same messages as JSON.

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

- **Matching** is by node type and, for code blocks, language. Matching `root` gives the plugin the
  whole document, for features such as a table of contents or custom inline syntax.
- **Replacements** are standard mdast nodes, so renderers know nothing about transforms.
- **Images** are self-contained SVG (no CSS variables, scripts or external references) or PNG.
  Every renderer supports both.
- **Each transform runs once**, sees the results of those before it, and gets all its matches in one
  request. With no matches it does not run.
- **Two transforms claiming the same code block language** is a config error, unless the config
  turns one off.

## Manifest

An external plugin is a directory containing `md-export-plugin.toml`:

```toml
contract = 1
name = "plantuml"
kind = "transform"
command = ["node", "plugin.js"]

[[match]]
type = "code"
lang = "plantuml"
```

A renderer has `format = "docx"` instead of `[[match]]`. The command runs in the plugin's
directory, without a shell. A plugin brings its own runtime or uses an installed one; a missing one
is reported by name.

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
    }
  ]
}
```

```json
{
  "contract": 1,
  "replacements": [
    {
      "id": "n1",
      "nodes": [{ "type": "image", "url": "asset:d1", "alt": "A to B" }]
    }
  ],
  "assets": { "d1": { "type": "image/svg+xml", "data": "<base64>" } },
  "errors": [{ "id": "n2", "message": "Unknown arrow" }]
}
```

Every requested ID appears in exactly one of `replacements` or `errors`. The core turns an error's
ID into a file and line.

A render request has `kind: "render"`, `format`, `options`, `document` (the tree) and `assets`. Its
response has `output`, base64, or `errors` with no ID.

## Versioning

`contract` is a whole number. Additions that old plugins can ignore keep it; anything else raises it.
The core states which versions it supports and refuses others by name. JSON Schemas for each version
are generated from the Rust types and published with each release.
