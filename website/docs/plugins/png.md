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

| Option           | Default            | Meaning                                                                                                            |
| ---------------- | ------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `paper`          | `a4`               | How wide the image is: the width of this paper, such as `a5` or `us-letter`                                        |
| `margin`         | `20mm`             | The space on all four sides, at least `5mm`                                                                        |
| `font`           | `Libertinus Serif` | Body text: a font that comes with md-export, or one on your computer                                               |
| `font_size`      | `11pt`             | Body text, from `1pt` to `100pt`. Headings scale with it                                                           |
| `scale`          | `2`                | How sharp it is, from 0.5 to 8. At `1`, A4 is 794 pixels wide, and at `2` it is 1587                               |
| `code_theme`     | `light`            | Highlighting colours: `light` or `dark`                                                                            |
| `contents_depth` | `3`                | How many levels of headings the contents of a [combined document](../jobs.md#combined-documents) list, from 1 to 6 |

- **There is a limit:** 32,767 pixels on a side, and 100 million in all, as many programs open nothing larger. That is about 14 pages
  of A4. For more, lower `scale` or write a PDF.
- **Links do not work**, as it is a picture. Nor can a screen reader read it, so describe it where you use it.
