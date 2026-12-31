---
search_title: Example documents made from Markdown
description: Whole documents made from Markdown with md-export, as PDF, Word and HTML, each with the files it is made from.
---

# Examples

Whole documents, each with the Markdown and data that it is made from. They are made up, and made by the latest release, in the usual look. [Designs](designs.md) has one document in each of the others. Copy one to start your own.

## Report

![A report with a list of contents, a bar chart, a table and footnotes](images/examples/report-1.png)

A [list of contents](plugins/contents.md), a [chart](plugins/charts.md) and a [table](plugins/tables.md) from CSV files, footnotes, and a [page on its side](markdown.md#page-breaks-and-wide-pages) for a wide table.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/report/report.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/report/report.html), [Word](https://md-export.jdc-projects.dev/examples/files/report/report.docx) or [one tall image](https://md-export.jdc-projects.dev/examples/files/report/report.png). [Its files](https://github.com/jdc-projects/md-export/tree/trunk/examples/report) are the Markdown and its data.

## Technical design

![A design with a callout, a sequence diagram and a state diagram](images/examples/design-1.png)

[Mermaid diagrams](plugins/mermaid.md), [callouts](plugins/callouts.md), highlighted code, and a list of tasks.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/design/design.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/design/design.html) or [Word](https://md-export.jdc-projects.dev/examples/files/design/design.docx). [Its files](https://github.com/jdc-projects/md-export/tree/trunk/examples/design) are one Markdown file.

## Handbook

![A page of a handbook with a diagram of a week, tasks and a table](images/examples/handbook-3.png)

Three files [combined into one document](jobs.md#combined-documents), with a list of contents, and links from one to another that still work. The name of the bakery is a [variable](variables.md), and the diagram is [in a file of its own](plugins/includes.md#diagrams-and-charts). It also has a [QR code](plugins/qr.md) and an [emoji by its name](plugins/emoji.md).

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/handbook/handbook.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/handbook/handbook.html) or [Word](https://md-export.jdc-projects.dev/examples/files/handbook/handbook.docx). [Its files](https://github.com/jdc-projects/md-export/tree/trunk/examples/handbook) are three Markdown files and a diagram.

## Paper

![A paper with formulas, code and a table](images/examples/paper-1.png)

[Formulas](plugins/maths.md), [numbered](plugins/numbering.md) figures and tables, and a section and code [from other files](plugins/includes.md), so that the code in the paper is the code that ran.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/paper/paper.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/paper/paper.html) or [Word](https://md-export.jdc-projects.dev/examples/files/paper/paper.docx). [Its files](https://github.com/jdc-projects/md-export/tree/trunk/examples/paper) are the Markdown, the code and the data.

## Cards

![Six cards in two rows, each with a large figure, a label and some text](images/examples/cards-1.png)

A plugin of one's own draws the cards. [Example plugins](plugins/examples.md#cards) explains how.

Open it as [PDF](https://md-export.jdc-projects.dev/examples/files/cards/cards.pdf), [HTML](https://md-export.jdc-projects.dev/examples/files/cards/cards.html) or [Word](https://md-export.jdc-projects.dev/examples/files/cards/cards.docx). [Its files](https://github.com/jdc-projects/md-export/tree/trunk/examples/cards) are the Markdown and the plugin.

## Make them yourself

With [md-export installed](install.md):

```bash
git clone https://github.com/jdc-projects/md-export
cd md-export
md-export --config examples/md-export.yaml
md-export --config examples/designs/md-export.yaml
md-export --config examples/cards/md-export.yaml
```

The documents are then in `examples/out`. The first config has a job for each format, and turns on every plugin that comes with md-export. The second has one for each design. The third adds a plugin, which is a program, so it is kept apart.
