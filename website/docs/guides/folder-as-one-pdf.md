---
search_title: Combine a folder of Markdown files into one PDF
description: Make one PDF of many Markdown files, with a list of contents, page numbers, and links between the files that still work.
---

# A folder of Markdown as one PDF

A handbook, a manual or a set of notes is easier to write as several files, and easier to read as one. With [md-export](../install.md), a short config joins them.

Here are three files in a folder `handbook`. The numbers put them in order:

```md title="handbook/01-welcome.md"
# Welcome

This is how we work. New here? Start with [your first day](02-first-day.md).
```

```md title="handbook/02-first-day.md"
# Your first day

1. Collect your key from Mei.
2. Read about [holidays](03-holidays.md#how-to-ask), so that you can plan yours.
```

```md title="handbook/03-holidays.md"
# Holidays

Everybody has 28 days a year.

## How to ask

Write to Amara two weeks before.
```

Save this as `md-export.yaml` beside the folder:

```yaml title="md-export.yaml"
version: 1
jobs:
  book:
    files: ["handbook/*.md"]
    output: handbook.pdf
    mode: combined
    title: Our handbook
    author: The team
```

Then run this there:

```bash
md-export
```

It writes `handbook.pdf`: a list of contents with page numbers, then each file from a new page.

![The first page: the title and a list of contents with page numbers](images/folder-as-one-pdf.png)

- **Links between the files still work.** They lead to the right place in the PDF, not to a file that the reader does not have.
- **The headings are also bookmarks**, which most PDF readers show at the side.
- **A new file joins by itself**, as the config takes every `.md` in the folder.

## In another order

To put a file first without renaming it, name it before the rest. It is only there once, even if a later pattern finds it too:

```yaml title="md-export.yaml"
version: 1
jobs:
  book:
    files:
      - handbook/03-holidays.md
      - "handbook/*.md"
    output: handbook.pdf
    mode: combined
    title: Our handbook
```

## As Word or a web page too

Add `output: handbook.docx` or `output: handbook.html` in a job of its own. `md-export` runs them all.

## More

- [All about jobs](../jobs.md)
- [A cover, a logo, headers and footers](../designs.md)
