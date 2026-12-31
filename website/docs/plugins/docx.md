---
search_title: Markdown to Word
description: Convert Markdown to a Word file that others can edit, with real headings, lists, tables and footnotes, and diagrams that stay sharp.
---

# Word

Writes a document as a Word file, for others to edit or comment on.

```bash
md-export convert report.md --format docx
```

![The Word file: a heading, a flowchart, a table, a task list, highlighted code and a footnote](images/word.png)

```yaml title="md-export.yaml"
version: 1
plugins:
  docx:
    options:
      paper: us-letter
      margin: 1in
      font: Georgia
```

| Option           | Default   | Meaning                                                                                                            |
| ---------------- | --------- | ------------------------------------------------------------------------------------------------------------------ |
| `paper`          | `a4`      | As for a [PDF](pdf.md), such as `a5` and `us-letter`, up to 22 inches on a side                                    |
| `margin`         | `20mm`    | All four sides. At least 5mm if there are page numbers                                                             |
| `font`           | `Calibri` | Body text: a [font from Google Fonts](../fonts.md#in-word), or one that your readers have                          |
| `font_size`      | `11pt`    | Body text, from 1pt to 100pt. Headings scale with it                                                               |
| `page_numbers`   | `true`    | The page number and count at the foot of each page                                                                 |
| `code_theme`     | `light`   | Colours of highlighted code: `light` or `dark`                                                                     |
| `contents_depth` | `3`       | How many levels of headings the contents of a [combined document](../jobs.md#combined-documents) list, from 1 to 6 |

Lengths are in `mm`, `cm`, `in` or `pt`.

- **Everything uses Word's own styles**, such as Heading 1 and List Bullet. Change a style in Word to restyle all that has it.
- **Lists, tables and footnotes are real ones**, so numbers follow when somebody adds an item, and header rows repeat on each
  page. Task lists have boxes to click.
- **[HTML](../markdown.md#html)** becomes what Word has for it, such as its highlighter for `<mark>`. `<details>` is always open.
- **Diagrams, charts and formulas** are pictures: sharp at any size in Word, and PNG in programs that cannot draw SVG.
- **[Contents](contents.md)**, also those of a combined document, have links but no page numbers. To add them, click the list in Word and press `F9`.
- **Tables have at most 63 columns**, as Word opens no wider ones. More is an error.
- **A font is in the file only if it is from [Google Fonts](../fonts.md#in-word).** If a reader does not have another, Word picks one.
- **A link whose address Word cannot read becomes plain text**, with a warning, besides [those that no format keeps](../markdown.md#links).
