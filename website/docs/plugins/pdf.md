---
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
| `font`           | `Libertinus Serif` | Body text: a built-in font, or one on your computer                                                                        |
| `font_size`      | `11pt`             | Body text, from 1pt to 100pt. Headings scale with it                                                                       |
| `page_numbers`   | `true`             | The page number and count at the foot of each page                                                                         |
| `code_theme`     | `light`            | Colours of highlighted code: `light` or `dark`                                                                             |
| `contents_depth` | `3`                | How many levels of headings the contents of a [combined document](../jobs.md#combined-documents) list, from 1 to 6         |

Lengths are in `mm`, `cm`, `in` or `pt`.

A font from your computer may be missing on another, where it is an error. The built-in fonts look the same everywhere.
