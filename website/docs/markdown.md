---
description: What Markdown md-export supports, with its front matter, images, links and HTML.
---

# Supported Markdown

md-export reads [CommonMark](https://commonmark.org) and
[GitHub Flavored Markdown](https://github.github.com/gfm/): tables, task lists, footnotes, ~~strikethrough~~, bare web
addresses and highlighted code. Mermaid code blocks become [diagrams](plugins/mermaid.md). Formulas, callouts and more are there too,
once you [turn on their plugins](plugins/index.md#turn-on-all-of-them).

Save documents as UTF-8, as nearly every editor does. Any other encoding is an error.

A footnote that nothing in the text refers to is left out, with a warning. One that only another footnote refers to comes right after that one.

## Front matter

Lines at the top of a document can give its title, subtitle, author, date, language and more. See [front matter](front-matter.md).

## Images

- **SVG, PNG, JPEG, GIF and WebP files** work, from the document's folder or those inside it. `--image-root` allows another folder.
- **Images on the web are never fetched.** A link takes their place, with a warning. The same goes for other types of file, such
  as TIFF.
- **GIF and WebP images that move** do so in HTML. A PDF, Word file or image shows their first picture.
- **A large picture gets smaller in the file**, to 300 pixels for each inch of an A4 page, which is as sharp as print. It looks the same and stays as large on the page, and a photo from a phone takes far less space. For more or fewer pixels, or on larger paper, set `picture_resolution` in the [config](config.md#settings) to another number, or to `original` to keep the file as it is.
- **For photos in a small PDF or Word file, use JPEG.** WebP images become PNG in a PDF or Word file, which can take more space.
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

## Page breaks and wide pages

Comments on a line of their own start a new page, or turn the pages on their side for what is wide. Other Markdown programs such as GitHub do not show them:

```md title="pages.md"
The end of the first part.

<!-- page break -->

## The second part

This table needs more room.

<!-- landscape -->

| Month | North | South | East | West | And many more |
| ----- | ----: | ----: | ---: | ---: | ------------: |
| May   |    12 |    40 |   31 |   25 |           118 |

<!-- portrait -->

Here the pages are upright again.
```

- **`landscape` counts until `portrait`**, or until the document ends. Both start a new page. Tables, pictures and code take the whole width, and so do the header and footer.
- **They work between the blocks of a document**, but not inside a list, quote, table or `<details>`, where they give a warning.
- **At the start or end, or twice in a row**, they add no empty page. After a title from [front matter](front-matter.md), one at the start does count.
- **In HTML** they count when the page is printed. One long [PNG](plugins/png.md) has no pages, so nothing happens there.
- **Paper that is wider than tall**, such as `presentation-16-9`, is never turned.

## Links

A link to a heading works as on GitHub: `[Images](#images)`. So does one to a place that HTML names, with an `id` on any tag or a `name` on `<a>`:

```md title="top.md"
<a id="top"></a>

# Our project

[Back to top](#top)
```

A link to another file, such as `setup.md`, stays as it is, and md-export does not look whether that file is there. In a [job](jobs.md#results), a link from one of its documents to another leads to what that becomes.

If two places have the same name, the link leads to the first. One that leads nowhere becomes plain text, with a warning.

Links to elsewhere can start with `http:`, `https:`, `mailto:`, `tel:`, `sms:`, `ftp:`, `irc:` or `xmpp:`, or be a path such as `notes/today.md`. Any other, such as `file:` or `javascript:`, becomes plain text with a warning, as it could run code or start a program.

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
- **Other attributes are ignored**, such as `style` and `class`. Comments are left out, but for [page breaks](#page-breaks-and-wide-pages).
- **Links and images follow the same rules** as in Markdown, so nothing comes from the web.

## Colours of code

The word after the backticks says which language the code is in, by its name or the end of its files' names, such as `python` or `py`. [Most languages](https://github.com/CosmicHorrorDev/two-face#syntaxes) have colours, but for those with a `*` in that list, such as PowerShell. Typst has colours too, as `typ`. A name that md-export does not know leaves the code in one colour, so for C# write `cs`, not `csharp`.

## Fonts and languages

Fonts for text, code, diagrams and emoji are built in. For a language that they lack, such as Chinese, see
[other languages](fonts.md#other-languages).

## Not supported

- **Callouts** (`> [!NOTE]`) are ordinary quotes, and **maths** (`$x^2$`) is ordinary text, until you turn on their plugins:
  [callouts](plugins/callouts.md) and [maths](plugins/maths.md).
- **Other files** are not brought in until you turn on [includes](plugins/includes.md), or [tables](plugins/tables.md) for data.
- **What other tools add to Markdown** stays as you wrote it, such as `==highlights==`, `[[wiki links]]`, `{.classes}` and lists of terms with `: ` before what they mean. For highlights, use `<mark>`.
- **Style sheets.** Choose or make a [design](designs.md) for how documents look.
- **Tables** with more than 100 columns (63 in [Word](plugins/docx.md)), lists nested more than 13 deep and quotes more than 26 deep are errors.
