---
search_title: Markdown to PDF, Word, HTML and PNG
slug: /
sidebar_label: Introduction
description: Convert Markdown to polished PDFs, Word files, web pages and images, with diagrams, charts and maths, and nothing else to install.
---

# md-export

md-export turns Markdown into a polished PDF, Word file, web page or image, with diagrams, charts and maths if you like. It is one download,
with no browser, LaTeX or anything else to install, and it needs no network. [Plugins](plugins/index.md) can add more, other formats too.

```bash
md-export convert report.md
```

This document:

````md title="report.md"
---
title: Tea round
author: The kitchen
---

# Tea round

How we make tea for **six people** without forgetting anyone.[^1]

```mermaid
flowchart LR
  ask[Ask everyone] --> boil[Boil the kettle] --> brew{Strong?}
  brew -- yes --> five[5 minutes]
  brew -- no --> two[2 minutes]
```

| Person | Milk | Sugars |
| ------ | :--: | -----: |
| Ada    | yes  |      0 |
| Grace  |  no  |      2 |

- [x] Buy tea
- [ ] Buy biscuits

```python
def cups(people):
    return people + 1  # one for the pot
```

[^1]: Again.
````

becomes this page:

![The PDF: a heading, a flowchart, a table, a task list, highlighted code and a footnote](images/report.png)

## What it does

- **Markdown as GitHub has it:** tables, task lists, footnotes and highlighted code. See [what is supported](markdown.md).
- **[Mermaid diagrams](plugins/mermaid.md)**, drawn by Mermaid itself.
- **PDFs that are good to read:** page numbers, bookmarks, links that work and tags for screen readers.
- **[Word files](plugins/docx.md)** that others can edit, with real headings, lists, tables and footnotes.
- **[HTML in one file](plugins/html.md):** light or dark, for any screen, with everything it needs inside.
- **[One image](plugins/png.md)** of a whole document, for a chat or a slide.
- **[Designs](designs.md)** that change the look of every format at once, also in your own colours and with your logo.
- **[Many files at once](jobs.md)**, each on its own or combined into one document with a list of contents.
- **[More, if you turn it on](plugins/index.md#turn-on-all-of-them):** formulas, callouts, charts, numbered figures, tables from data, QR codes and emoji by their names.
- **[Plugins](plugins/index.md) in any language**, to change a document or write another format.
- **[Safe with files from others](safety.md):** a document never runs code.

Next: [install it](install.md), then the [quick start](quick-start.md).
