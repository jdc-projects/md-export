---
search_title: Markdown to HTML in one file
description: Turn Markdown into one web page that holds its own pictures and styles, and set its theme, font and contents.
---

# HTML

Writes a document as one web page. The file holds its pictures and styles, so you can send it to somebody or open it without
a network.

```bash
md-export convert report.md --format html
```

```yaml title="md-export.yaml"
version: 1
plugins:
  html:
    options:
      theme: light
      font: Georgia
      contents: true
```

| Option           | Default     | Meaning                                                                                                                                                     |
| ---------------- | ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `theme`          | `auto`      | `light`, `dark`, or `auto` for what the reader's device prefers. It always prints light                                                                     |
| `font`           | `system-ui` | Body text: a [font from Google Fonts](../fonts.md#in-html), one that your readers have, or a general one: `system-ui`, `sans-serif`, `serif` or `monospace` |
| `width`          | `48rem`     | The widest that text gets, in `rem`, `em`, `ch`, `px`, `mm` or `cm`, or `none`                                                                              |
| `contents`       | `false`     | Lists the headings first. A [combined document](../jobs.md#combined-documents) always does                                                                  |
| `contents_depth` | `3`         | How many levels of headings to list, from 1 to 6                                                                                                            |

- **Nothing in it runs or loads.** The page has no scripts, and tells browsers to allow none.
- **Some links become plain text**, with a warning: those that could run code, such as `javascript:`, or that start a program.
- **A font is in the file only if it is from [Google Fonts](../fonts.md#in-html).** If a reader does not have another, they see their system's.
- **An image that is used many times is in the file each time**, so a large one makes a large file.
- **In dark, diagrams and pictures stay on white**, as most are drawn for it.
