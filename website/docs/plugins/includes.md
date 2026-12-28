---
search_title: Include files in Markdown
description: Bring other Markdown files, and code from the file where it lives, into a document.
---

# Includes

Brings in other Markdown files, and code from the file where it lives, so that samples do not go stale. It is off until you turn
it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  includes:
    enabled: true
```

With these two files:

```md title="parts/setup.md"
## Setting up

This becomes part of the guide.
```

```rust title="src/add.rs"
mod sums {
    // ANCHOR: add
    pub fn add(a: u32, b: u32) -> u32 {
        a + b
    }
    // ANCHOR_END: add
}
```

each `include` block here is replaced by the file that it names:

````md title="guide.md"
# Guide

```include
file: parts/setup.md
```

```include
file: src/add.rs
section: add
```
````

A **Markdown file** (`.md` or `.markdown`) becomes part of the document. It can hold anything that the main document can, more
includes too, and you can link to its headings. Its front matter is left out. **Any other file** is shown as code.

| Setting   | Meaning                                                                                                     |
| --------- | ----------------------------------------------------------------------------------------------------------- |
| `file`    | The file, relative to the one that names it, with `/` between folders                                       |
| `lines`   | Only these lines of code: `5`, `5-10`, or `5-` for the rest                                                 |
| `section` | Only the code between comments with `ANCHOR: name` and `ANCHOR_END: name`, which stays right as lines move  |
| `lang`    | The language to colour the code as, by default the file's extension. With it, Markdown is shown as code too |

- **Values are plain text**, as in the config. Put one that holds ` #` or `: ` in quotes.
- **For part of a Markdown file**, add `lang: md`, as a part can only be shown as code.
- **Code chosen with `lines` or `section`** loses the indentation that all its lines share. With `section`, lines with `ANCHOR` or
  `ANCHOR_END` are left out. If two sections have the same name, the first counts.
- **Files must be inside the [image root](../safety.md)**, as images must, and on your computer.
- **A mistake stops the conversion**, such as a missing file or files that include each other. The message names the file and
  line that hold the include. With `on_error: warn`, the outermost include stays as it was written, without any of its files.
