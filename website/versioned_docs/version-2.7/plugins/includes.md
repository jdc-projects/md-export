---
search_title: Include files in Markdown
description: Bring other Markdown files, code from where it lives, and diagrams and charts from files into a document.
---

# Includes

Brings other files into a document: chapters, text that several documents share, code, diagrams and charts. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  includes:
    enabled: true
```

Each `include` block is then replaced by the file that it names. What comes in can include more files.

## Chapters and shared text

With this file:

```md title="parts/setup.md"
## Setting up

This becomes part of the guide.
```

a document takes it in where it says so, and so can any other document:

````md title="guide.md"
# Guide

```include
file: parts/setup.md
```
````

A Markdown file (`.md` or `.markdown`) can hold anything that the main document can, and you can link to its headings. Its front matter is left out.

To make one document of files that stand by themselves, use a [combined job](../jobs.md#combined-documents) instead.

## Code from where it lives

So that a sample does not go stale, take it from the code itself:

```rust title="src/add.rs"
mod sums {
    // ANCHOR: add
    pub fn add(a: u32, b: u32) -> u32 {
        a + b
    }
    // ANCHOR_END: add
}
```

````md title="code.md"
The function:

```include
file: src/add.rs
section: add
```

Its first line, and the whole file:

```include
file: src/add.rs
lines: 3
```

```include
file: src/add.rs
```
````

A `section` is what is between comments with `ANCHOR: name` and `ANCHOR_END: name`, so it stays right as lines move.

## Diagrams and charts

A [Mermaid](mermaid.md) diagram can be in a `.mmd` file, which other programs open too, and a [chart](charts.md) in a `.vl.json` file. They are drawn as if they were in the document:

```text title="flow.mmd"
flowchart LR
  Harbour --> Island --> Lighthouse
```

````md title="route.md"
```include
file: flow.mmd
```
````

If the plugin for one is off, it is shown as code.

## Files for other plugins

`lang` says what a file is taken for, if its name does not. Any plugin that reads blocks of code in that language then gets it:

````md
```include
file: network.puml
lang: plantuml
```
````

For all files with that ending, say it once in the config. This also adds to, or changes, what is known already:

```yaml title="languages.yaml"
version: 1
plugins:
  includes:
    enabled: true
    options:
      languages:
        puml: plantuml
        mmd: text # shows diagrams as code
```

## Show the source

To show a file as code that would become text or be drawn, name a language for its colours:

````md title="source.md"
```include
file: parts/setup.md
lang: md
```

```include
file: flow.mmd
lang: text
```
````

## Settings

| Setting   | Meaning                                                                                                  |
| --------- | -------------------------------------------------------------------------------------------------------- |
| `file`    | The file, relative to the one that names it, with `/` between folders                                    |
| `lines`   | Only these lines of code: `5`, `5-10`, or `5-` for the rest                                              |
| `section` | Only the code between comments with `ANCHOR: name` and `ANCHOR_END: name`                                |
| `lang`    | What the file is taken for, by default what `languages` says of the end of its name, or else that itself |

| Option      | Default                                                    | Meaning                                                                       |
| ----------- | ---------------------------------------------------------- | ----------------------------------------------------------------------------- |
| `languages` | `mmd` and `mermaid` for Mermaid, `vl.json` for `vega-lite` | The language of files, by the end of their name. The longest that fits counts |

- **Pictures** need no include, as [Markdown has them](../markdown.md#images). For a CSV or JSON file as a table, use the [tables plugin](tables.md).
- **Values are plain text**, as in the config. Put one that holds ` #` or `: ` in quotes.
- **For part of a Markdown file**, add `lang: md`, as a part can only be shown as code.
- **Code chosen with `lines` or `section`** loses the indentation that all its lines share. With `section`, lines with `ANCHOR` or `ANCHOR_END` are left out. If two sections have the same name, the first counts.
- **Files must be inside the [image root](../safety.md)**, as images must, and on your computer.
- **A mistake stops the conversion**, such as a missing file or files that include each other. The message names the file and line where it is. With `on_error: warn`, the outermost include stays as it was written, without any of its files.
