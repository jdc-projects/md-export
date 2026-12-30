---
search_title: Number figures and tables in Markdown, and refer to them
description: Number the captions of figures and tables in Markdown, refer to them in the text, and list them.
---

# Numbering

Numbers the [captions](../markdown.md#captions) of figures and tables, so that you can refer to them and list them. The numbers stay right when you add or move one. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  numbering:
    enabled: true
```

````md title="report.md"
# Ferries

As [Table 1](#trips) shows, most trips are on the north route.

![Three boats](logo.svg "The harbour")

| Route | Trips |
| ----- | ----: |
| North |   412 |

: <a id="trips"></a>Trips by route in the first quarter

## Tables

```figures
of: tables
```
````

The captions are then "**Figure 1.** The harbour" and "**Table 1.** Trips by route in the first quarter". What has a table is a table, and anything else is a figure: pictures, diagrams, charts and code. Without a caption, it has no number.

## Refer to one

Link to it, and write what the reference should say, with any number: `[Table 1](#trips)`. md-export puts in the right one. A link without text, `[](#trips)`, does the same, but GitHub shows nothing for it. Links with other words keep them.

A caption has a name made from its text, as a heading has: `#the-harbour` for "The harbour". For a shorter one that stays when you change the text, put `<a id="trips"></a>` in the caption. If a heading or another caption has that name already, `-1` comes after it, as with headings: `#the-harbour-1`. A link without text that leads to something without a number stays empty, with a warning.

## List them

A `figures` block becomes a list of all figures in the document, with links, and with page numbers in a PDF. With `of: tables` it lists the tables.

## Options

| Option       | Default  | Meaning                                                                                               |
| ------------ | -------- | ----------------------------------------------------------------------------------------------------- |
| `figure`     | `Figure` | The word before the number of a figure, such as `Abbildung`                                           |
| `table`      | `Table`  | The word before that of a table                                                                       |
| `separator`  | `.`      | What comes after the number in a caption                                                              |
| `by_chapter` | `false`  | Start again in each chapter, as in "Figure 2.1". Chapters are the largest headings, but for the title |

- **In Word**, the numbers, references and lists are its own, so they stay right when you edit the file: select everything and press `F9`. That also adds the page numbers to the lists. Only in footnotes are they plain text.
- **In a [combined document](../jobs.md#combined-documents)**, numbers go on from one file to the next, and links to a caption in another one, such as `other.md#trips`, work. Each list has what is in its own file.
- **Without combining**, a link to a caption in another file keeps the text that you gave it.
- **Figures in footnotes** come after all others.
- **A plugin of your own** that makes captions, or tables, needs a [`priority`](../config.md#settings) above 60, as what comes later has no number.
- **A mistake in a block** stops the conversion. With `on_error: warn`, nothing in the document is numbered.
