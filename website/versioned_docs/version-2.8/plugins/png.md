---
search_title: Markdown to PNG
description: Turn Markdown into one tall image, or one for each page, for a chat, a slide or a README.
---

# PNG

Writes a document as one image, for a chat, a slide or a README. It looks like the [PDF](pdf.md), but without page breaks, and
is as tall as what is in it.

```bash
md-export convert report.md --format png
```

```yaml title="md-export.yaml"
version: 1
plugins:
  png:
    options:
      paper: a5
      margin: 10mm
      scale: 3
```

| Option           | Default            | Meaning                                                                                                                                                                         |
| ---------------- | ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `paper`          | `a4`               | How wide the image is: the width of this paper, such as `a5` or `us-letter`                                                                                                     |
| `margin`         | `20mm`             | The space on all four sides, at least `5mm` with page numbers                                                                                                                   |
| `font`           | `Libertinus Serif` | Body text: a [built-in font, one from Google Fonts](../fonts.md), or one on your computer                                                                                       |
| `font_size`      | `11pt`             | Body text, from `1pt` to `100pt`. Headings scale with it                                                                                                                        |
| `pages`          | `together`         | `together` for one image, or `separate` for an image of each page                                                                                                               |
| `page_numbers`   | `true`             | Shows the page number and count at the foot of each page, if they are separate                                                                                                  |
| `scale`          | `2`                | How sharp it is, from 0.5 to 8. At `1`, A4 is 794 pixels wide, and at `2` it is 1587. Above `3`, large pictures need a higher [`picture_resolution`](../config.md#settings) too |
| `code_theme`     | `light`            | Highlighting colours: `light` or `dark`                                                                                                                                         |
| `contents_depth` | `3`                | How many levels of headings the contents of a [combined document](../jobs.md#combined-documents) list, from 1 to 6                                                              |

- **Separate pages** are those of the PDF. `report.png` becomes `report-1.png`, `report-2.png` and so on, or `report-01.png` if there
  are ten or more. They cannot go to standard output. If the document gets shorter, md-export leaves the images of its last
  pages, and warns you of one. `--strict` does not count that warning.
- **There is a limit:** 32,767 pixels on a side, and 100 million in all, as many programs open nothing larger. That is about 14 pages
  of A4. For more, set `pages` to `separate`, lower `scale` or write a PDF.
- **Links do not work**, as it is a picture. Nor can a screen reader read it, so describe it where you use it.
