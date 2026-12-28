---
search_title: Mermaid diagrams in Markdown
description: Draw Mermaid diagrams in a PDF, web page or image made from Markdown, and set their theme.
---

# Mermaid

Draws code blocks marked `mermaid` as diagrams, with [Mermaid](https://mermaid.js.org) itself. Every type of diagram in its
documentation works.

````md title="diagram.md"
```mermaid
sequenceDiagram
  accTitle: Ordering tea
  Ada->>Grace: Tea?
  Grace-->>Ada: Yes please
```
````

`accTitle` and `accDescr` become the text that a screen reader reads.

```yaml title="md-export.yaml"
version: 1
plugins:
  mermaid:
    options:
      theme: neutral
      config:
        flowchart:
          curve: linear
        themeVariables:
          lineColor: "#ff0000"
```

| Option    | Default   | Meaning                                                                                               |
| --------- | --------- | ----------------------------------------------------------------------------------------------------- |
| `theme`   | `default` | One of [Mermaid's themes](https://mermaid.js.org/config/theming.html)                                 |
| `shadows` | `false`   | The theme's shadows around boxes. In a PDF they turn each box into a picture, which is slower to draw |
| `config`  | `{}`      | Any other [Mermaid setting](https://mermaid.js.org/config/schema-docs/config.html)                    |

- **A diagram's own settings win** over these.
- **A broken diagram stops the conversion**, unless the config has `on_error: warn`.
- **Fonts are the built-in ones**, whatever a diagram asks for, so that it looks the same everywhere.
- **Dates** are always in UTC, and "today" is the document's date.
- **Extra layouts and icon packs** that Mermaid publishes separately, such as ELK, are not included. Mermaid falls back to
  simpler ones, with a warning.
