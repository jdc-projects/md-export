---
description: Make your first PDF or web page from Markdown, change how it looks, and convert many files at once.
---

# Quick start

Once md-export is [installed](install.md), save this as `hello.md`:

````md title="hello.md"
# Hello

A paragraph with **bold** text and a [link](https://commonmark.org).

```mermaid
flowchart LR
  Markdown --> PDF
```
````

Then convert it:

```bash
md-export convert hello.md
```

This writes `hello.pdf` beside it, and says so. For a web page instead, add `--format html`.

## Change how it looks

Save this as `md-export.yaml` in the same folder:

```yaml title="md-export.yaml"
version: 1
plugins:
  pdf:
    options:
      paper: us-letter
      font_size: 12pt
  mermaid:
    options:
      theme: forest
```

Convert it again, and the PDF has the new paper, text size and colours. The [PDF](plugins/pdf.md) and
[Mermaid](plugins/mermaid.md) pages list every option.

## Turn on more

Of the plugins that change a document, only Mermaid is on at first. Until you turn on the others, what they read stays as you wrote it: `$x^2$`, `> [!NOTE]` or `:tada:`. For formulas and callouts, `md-export.yaml` becomes:

```yaml title="md-export.yaml"
version: 1
plugins:
  pdf:
    options:
      paper: us-letter
      font_size: 12pt
  mermaid:
    options:
      theme: forest
  maths:
    enabled: true
  callouts:
    enabled: true
```

See [all of them](plugins/index.md#turn-on-all-of-them).

## Convert many files

Add a job to the end of `md-export.yaml`, which is now:

```yaml title="md-export.yaml"
version: 1
plugins:
  pdf:
    options:
      paper: us-letter
      font_size: 12pt
  mermaid:
    options:
      theme: forest
  maths:
    enabled: true
  callouts:
    enabled: true
jobs:
  book:
    files: ["*.md"]
    output: book.pdf
    mode: combined
```

Then `md-export run book` makes one PDF of every Markdown file in the folder, with a list of contents. See
[jobs](jobs.md) for the rest.
