---
description: What Markdown md-export supports, with its front matter, images, links and HTML.
---

# Supported Markdown

md-export reads [CommonMark](https://commonmark.org) and
[GitHub Flavored Markdown](https://github.github.com/gfm/): tables, task lists, footnotes, ~~strikethrough~~, bare web
addresses and highlighted code. Mermaid code blocks become [diagrams](plugins/mermaid.md).

## Front matter

Settings at the top of a document, in YAML, describe it. All are optional:

```md title="front-matter.md"
---
title: Annual report
author: [Ada, Grace]
date: 2026-01-31
lang: en-GB
---

# Annual report
```

They become the title, authors, creation date and language of the PDF or page. They cannot change how md-export works, so a document
can't turn on a plugin.

## Images

- **SVG, PNG and JPEG files** work, from the document's folder or those inside it. `--image-root` allows another folder.
- **Images on the web are never fetched.** A link takes their place, with a warning. The same goes for other types of file, such
  as WebP.
- An image is as large as in a browser, unless it has to shrink to fit the page.
- What an SVG would load from elsewhere is removed, with a warning.

## Links

A link to a heading works as on GitHub: `[Images](#images)`. One that leads nowhere becomes plain text, with a warning.

## HTML

`<br>` is a line break, and comments are dropped. Other tags are left out, with a warning. Text between tags within a line
stays, but a block of HTML, such as a `<div>` on a line of its own, goes with everything up to the next
blank line.

## Fonts and languages

In a PDF, fonts for text, code, diagrams and emoji are built in, so it looks the same everywhere. For characters they lack,
such as Chinese, md-export uses your computer's fonts, with a warning. A character that no font has is drawn as a box, also
with a warning. An [HTML page](plugins/html.md) uses the fonts of whoever reads it.

## Not supported

- **Callouts** (`> [!NOTE]`) are ordinary quotes, and **maths** (`$x^2$`) is ordinary text, until you turn on their plugins:
  [callouts](plugins/callouts.md) and [maths](plugins/maths.md).
- **Other files** are not brought in until you turn on [includes](plugins/includes.md), or [tables](plugins/tables.md) for data.
- **Style sheets and page breaks.** The options of [PDF](plugins/pdf.md), [HTML](plugins/html.md) and [PNG](plugins/png.md) cover paper, width and fonts.
- **Tables** with more than 100 columns, lists nested more than 13 deep and quotes more than 26 deep are errors.
