---
search_title: Markdown to PDF
description: Turn Markdown into a PDF, and set its paper, margins, font, page numbers and code colours.
---

# PDF

Writes PDFs with page numbers, bookmarks, highlighted code and tags for screen readers. It uses
[Typst](https://typst.app), which is built in.

```yaml title="md-export.yaml"
version: 1
plugins:
  pdf:
    options:
      paper: us-letter
      margin: 1in
      code_theme: dark
```

| Option           | Default            | Meaning                                                                                                                    |
| ---------------- | ------------------ | -------------------------------------------------------------------------------------------------------------------------- |
| `paper`          | `a4`               | Any of [Typst's paper names](https://typst.app/docs/reference/layout/page/#parameters-paper), such as `a5` and `us-letter` |
| `margin`         | `20mm`             | All four sides. At least 5mm if there are page numbers                                                                     |
| `font`           | `Libertinus Serif` | Body text: a [built-in font, one from Google Fonts](../fonts.md), or one on your computer                                  |
| `font_size`      | `11pt`             | Body text, from 1pt to 100pt. Headings scale with it                                                                       |
| `page_numbers`   | `true`             | The page number and count at the foot of each page                                                                         |
| `code_theme`     | `light`            | Colours of highlighted code: `light` or `dark`                                                                             |
| `contents_depth` | `3`                | How many levels of headings the contents of a [combined document](../jobs.md#combined-documents) list, from 1 to 6         |

Lengths are in `mm`, `cm`, `in` or `pt`.

## Screen readers

Each PDF has tags that tell a screen reader what is a heading, list, table or link, and in which order to read. We check this with
[veraPDF](https://verapdf.org), by the rules of PDF/UA-1, the standard for accessible PDFs. md-export does not mark its PDFs as following that
standard, as some of it is up to you, and a link in the header of a table is not tagged where that header is there again on another page:

- **Describe each picture** in its square brackets. One without a description is left out when read aloud, and if it is all there is in a link, so is what the link is for.
- **Start with a heading of level 1**, and leave out no level below it.
- **Say the language** in the [front matter](../front-matter.md), if it is not English.

A heading that is longer than a page, as with very large text, cannot always be tagged, such as one with a footnote in a list or quote. The PDF then has no tags at all, and a warning says so.
