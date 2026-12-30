---
description: What Markdown md-export supports, with its front matter, images, links and HTML.
---

# Supported Markdown

md-export reads [CommonMark](https://commonmark.org) and
[GitHub Flavored Markdown](https://github.github.com/gfm/): tables, task lists, footnotes, ~~strikethrough~~, bare web
addresses and highlighted code. Mermaid code blocks become [diagrams](plugins/mermaid.md).

A footnote that nothing in the text refers to is left out, with a warning.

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

They become the title, authors, creation date and language of the PDF, Word file or page. Without a `title`, that is the first heading. They cannot change how md-export works, so a document
can't turn on a plugin.

`variables` there gives values for `{{name}}` in the document: see [variables](variables.md).

## Images

- **SVG, PNG, JPEG, GIF and WebP files** work, from the document's folder or those inside it. `--image-root` allows another folder.
- **Images on the web are never fetched.** A link takes their place, with a warning. The same goes for other types of file, such
  as TIFF.
- **GIF and WebP images that move** do so in HTML. A PDF, Word file or image shows their first picture.
- **For photos in a small PDF or Word file, use JPEG.** WebP images become PNG in a PDF or Word file, which takes more space.
- An image is as large as in a browser, unless it has to shrink to fit the page.
- What an SVG would load from elsewhere is removed, with a warning.

## Captions

The title of a picture that stands by itself is its caption. A paragraph that starts with `: ` right after a picture, code block or table is a caption too, and can have bold, links and so on:

````md title="captions.md"
![A boat in a circle](logo.svg "Our logo since 2019")

```mermaid
flowchart LR
  Book --> Pay
```

: From booking to boarding, _online or at the desk_

| Route | Trips |
| ----- | ----: |
| North |   412 |

: Trips by route in the first quarter
````

- **They are above tables and below all else**, and stay on the same page where both fit. A [design](designs.md#your-own-design) can say how they look.
- **Whatever a plugin makes of a code block** can have one, such as a diagram, chart or included file.
- **To number them**, as in "Figure 1", turn on [numbering](plugins/numbering.md).
- **In HTML**, `<figcaption>` and `<caption>` do the same.
- For a paragraph that should start with `: ` there, write `\: `.
- GitHub shows a line with `: ` as ordinary text, and the title of a picture when you point at it.
- A picture within text has no caption. HTML shows its title when you point at it, and other formats leave it out, with a warning.

## Links

A link to a heading works as on GitHub: `[Images](#images)`. So does one to a place that HTML names, with an `id` on any tag or a `name` on `<a>`:

```md title="top.md"
<a id="top"></a>

# Our project

[Back to top](#top)
```

If two places have the same name, the link leads to the first. One that leads nowhere becomes plain text, with a warning.

## HTML

The HTML that GitHub allows in Markdown works the same way here, in every format:

| HTML                                                                       | Becomes                                                                          |
| -------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `<h1>` to `<h6>`, `<p>`, `<br>`, `<hr>`, `<blockquote>`                    | Headings, paragraphs, line breaks, lines and quotes                              |
| `<ul>`, `<ol>`, `<li>`, `<table>`                                          | Lists and tables                                                                 |
| `<b>`, `<strong>`, `<i>`, `<em>`, `<s>`, `<del>`, `<code>`, `<pre>`, `<a>` | Bold, italic, struck out, code and links                                         |
| `<img>`                                                                    | An image. `width` and `height` set its size                                      |
| `<figure>` with `<figcaption>`, `<table>` with `<caption>`                 | What is in it, with a [caption](#captions)                                       |
| `<picture>`                                                                | The `<img>` in it                                                                |
| `<sub>`, `<sup>`, `<kbd>`, `<mark>`                                        | H₂O, x², a key and marked text                                                   |
| `<details>` and `<summary>`                                                | A part to open and close in HTML. In a PDF, Word file or image it is always open |
| `<div>`, `<span>`, `<section>` and the like                                | What is in them, Markdown included                                               |

```html title="sizes.html"
<img src="images/logo.png" alt="Logo" width="200" />
<img src="images/wide.png" alt="Wide" width="50%" />
```

````md title="more.md"
<div align="center">

# Our project

Press <kbd>Ctrl</kbd> + <kbd>C</kbd> to stop it.

</div>

<details>
<summary>The whole log</summary>

```
Started
```

</details>
````

- **`align`** puts text, images and tables at the left, centre or right. It works on `<p>`, `<div>`, headings, tables and cells, and for the Markdown and diagrams inside, except lists.
- **Text does not flow around an image**, so `align` on `<img>` does nothing.
- **Sizes are in pixels**, or for the width in per cent of the space. With only one of the two, the image keeps its shape.
- **Other tags are left out**, with a warning, but the words in them stay. `<script>`, `<style>`, `<iframe>` and `<template>` go with all that is in them.
- **Merged cells** of a table become single ones, and a list in a cell becomes lines of text, both with a warning.
- **Code in a cell of an HTML table** stays code, so a diagram or an included file does not work there.
- **Other attributes are ignored**, such as `style` and `class`. Comments are left out.
- **Links and images follow the same rules** as in Markdown, so nothing comes from the web.

## Fonts and languages

Fonts for text, code, diagrams and emoji are built in. For a language that they lack, such as Chinese, see
[other languages](fonts.md#other-languages).

## Not supported

- **Callouts** (`> [!NOTE]`) are ordinary quotes, and **maths** (`$x^2$`) is ordinary text, until you turn on their plugins:
  [callouts](plugins/callouts.md) and [maths](plugins/maths.md).
- **Other files** are not brought in until you turn on [includes](plugins/includes.md), or [tables](plugins/tables.md) for data.
- **Style sheets and page breaks.** Choose or make a [design](designs.md) for how documents look.
- **Tables** with more than 100 columns (63 in [Word](plugins/docx.md)), lists nested more than 13 deep and quotes more than 26 deep are errors.
