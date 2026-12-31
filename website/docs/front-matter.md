---
search_title: Front matter for Markdown documents
description: Every field that md-export reads at the top of a Markdown document, such as its title, subtitle, author, date and language.
---

# Front matter

Lines in YAML at the top of a document, between two `---`, describe it. All fields are optional:

```md title="report.md"
---
title: Annual report
subtitle: What we did, and what comes next
author: [Ada Lovelace, Grace Hopper]
date: 2026-01-31
lang: en-GB
variables:
  product: Harbour
---

# Annual report

How {{product}} did this year.
```

## Fields

| Field       | Takes                                                                                                                  | Without it                                                                                     |
| ----------- | ---------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `title`     | Text. Put it in quotes if it has a colon and a space in it: `title: "Tea: a guide"`                                    | The first heading, if there is one                                                             |
| `subtitle`  | Text, for a line below the title                                                                                       | No subtitle                                                                                    |
| `author`    | One name, `author: Ada`, or a list, `author: [Ada, Grace]`                                                             | No author                                                                                      |
| `authors`   | The same as `author`, for [other tools](#authors)                                                                      | No author                                                                                      |
| `date`      | A day, `2026-01-31`, or a time too, `2026-01-31T09:30:00` or `2026-01-31T09:30:00+02:00`. A time without a zone is UTC | The time of the conversion, or [`SOURCE_DATE_EPOCH`](command-line.md#the-same-file-every-time) |
| `lang`      | A language code, such as `en-GB`, `de` or `zh-Hans`                                                                    | English in a PDF or page, and in Word the reader's own                                         |
| `variables` | Names with a value each, for `{{name}}` in this document. See [variables](variables.md)                                | Only those of the config, job or command line                                                  |

A date in another form, such as `31 January 2026`, or a language by its name, such as `english`, is an error.

### Authors

`authors` means the same as `author`, for documents that another tool reads too. Use one of them: names in both are an error. A [job](jobs.md) only has `author`.

Each author can also be a table, as Docusaurus has them. Its `name` counts, and the rest is ignored:

```yaml
authors:
  - name: Ada Lovelace
    url: https://example.com/ada
  - name: Grace Hopper
```

A short name that stands for somebody in another file, such as `authors: ada` or `key: ada` without a `name`, shows as it is.

## Where they show

The subtitle is on the page, below the title. None of the others adds text to the page by itself, and the title there is a heading that you write.

| Field      | PDF                                                                                                 | Word                                   | HTML                                                               | PNG                                 |
| ---------- | --------------------------------------------------------------------------------------------------- | -------------------------------------- | ------------------------------------------------------------------ | ----------------------------------- |
| `title`    | The name of the window or tab, and in the properties                                                | In the properties                      | The name of the tab, and in search results                         | Nowhere                             |
| `subtitle` | On the page                                                                                         | On the page                            | On the page                                                        | On the page                         |
| `author`   | In the properties                                                                                   | In the properties                      | In `<meta name="author">`                                          | Nowhere                             |
| `date`     | In the properties, as when it was made                                                              | In the properties, as when it was made | In `<meta name="dcterms.created">`                                 | Nowhere                             |
| `lang`     | How screen readers say it, where words break in justified text, and the title of a list of contents | What Word checks the spelling in       | How screen readers say it, and where words break in justified text | As in a PDF, but for screen readers |

- **To show the title, authors or date** on the page, use the header, footer or cover of a [design](designs.md#logo-header-footer-and-cover). A date is in words there if the document is in English, and else like `2026-01-31`.
- **The subtitle** is below the level 1 heading that is the title, and moves to the cover with it. That is the one with the words of `title`, or else the first. If there is none, `title` is put above the subtitle. Each design has a [look](designs.md#settings) for it. It is no heading, so it is not in a list of contents.
- **A language that is written from the right**, such as `ar` or `he`, turns the whole document round.
- **Set `lang` if the document is not in English**, so that screen readers can say it.

## What does not go here

- **Settings of md-export**, such as `design`, `plugins` or `on_error`. They go in the [config](config.md), so that a document from somebody else can't change how md-export works. In front matter they give a warning.
- **Fields of other tools**, such as `tags`, `layout` or `description`, are ignored without a word, so the same file works in both.

## In a job

- **`date` and `lang`** of a [job](jobs.md) are for documents that have none.
- **In a [combined document](jobs.md#combined-documents)**, the title, subtitle, author, date and language come from the job alone, as the documents may disagree. The `subtitle` of a document is then below its own title. Without a `title` there, its first heading is the title. If a document does not start with a level 1 heading, its `title` becomes that. Its `variables` still count, for its own text.
