---
search_title: Table of contents in Markdown
description: Put a table of contents where you want it in a Markdown document, with page numbers in a PDF.
---

# Contents

Lists the headings of a document where you want them, each with a link. A PDF shows their page numbers too. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  contents:
    enabled: true
```

Then a `contents` block is replaced by a list of the headings after it:

````md title="report.md"
# My report

```contents
depth: 2
```

## First section

### A detail

## Second section
````

| Setting | Meaning                                                                                                          |
| ------- | ---------------------------------------------------------------------------------------------------------------- |
| `depth` | How many levels of headings to list, from 1 to 6, by default 3. The largest heading after the block is the first |

An empty block works too.

- **Only headings after the block** are listed, so the title above it is not.
- **PDF**, and [PNG](png.md) with `pages: separate`, show page numbers. HTML and one long PNG have none.
- **In Word**, it is a table of contents of Word's own, unless the block is inside something else, such as a quote. To add the page numbers, or headings that you wrote in Word, click the list and press `F9`.
- **Headings from [included files](includes.md)** are listed too.
- **In a [combined document](../jobs.md#combined-documents)**, which starts with a list of all headings, a block lists those of its own document.
- **A block with no headings after it** draws nothing, with a warning.
- **A mistake in a block** stops the conversion. With `on_error: warn`, none of the document's `contents` blocks becomes a list.
- **A plugin that changes headings**, such as one that numbers them, needs a `priority` above 50 for the list to have the change.
