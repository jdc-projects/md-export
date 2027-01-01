---
search_title: Convert many Markdown files at once
description: Convert many Markdown files at once, each on its own or all as one document, with jobs in md-export's config.
---

# Jobs

A job in the [config](config.md) converts a set of files:

```yaml title="md-export.yaml"
version: 1
jobs:
  handbook:
    files: [intro.md, "guide/**/*.md"]
    exclude: [guide/drafts]
    output: dist/handbook.zip
  book:
    files: [intro.md, "guide/**/*.md"]
    exclude: [guide/drafts]
    output: dist/book.pdf
    mode: combined
    title: The handbook
    options:
      pdf:
        paper: a5
```

`md-export run handbook` runs one of them, and `md-export` alone runs them all. Jobs that add no plugins need no
[trust](safety.md).

A real one is [md-export's own](https://github.com/jdc-projects/md-export/blob/trunk/md-export.yaml), which makes one HTML page
of these docs.

## Settings

| Setting                                     | Meaning                                                                                                       |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `files`                                     | What to convert, in this order. The matches of each pattern are in order of path                              |
| `exclude`                                   | What to leave out. A folder stands for everything in it                                                       |
| `output`                                    | The archive, folder or file to write                                                                          |
| `mode`                                      | `zip`, the default, puts the results in one archive; `files` in a folder; `combined` makes one document       |
| `format`                                    | As `--format`                                                                                                 |
| `title`, `subtitle`, `author`               | Those of a combined document                                                                                  |
| `date`, `lang`                              | For documents that have none in their [front matter](front-matter.md)                                         |
| `image_root`                                | As `--image-root`                                                                                             |
| `strict`                                    | As `--strict`                                                                                                 |
| `design`                                    | A [design](designs.md) instead of the config's own                                                            |
| `variables`                                 | [Values](variables.md) for `{{name}}` in its documents, and in its `output`, `title`, `subtitle` and `author` |
| `on_error`, `picture_resolution`, `options` | Instead of the config's own. `options` are those of each plugin, by its name                                  |

## Patterns

`*` matches anything within a name, `?` one character, `[a-z]` one of those, and `**` any folders. Names that start with a
dot need one in the pattern. A pattern that matches nothing is an error.

Paths start from the config file's folder. In a user's or the computer's config they start from the current one, so
that its jobs work for any project.

## Results

- md-export converts several files at the same time, of all jobs, as many as suit your computer. It writes the results, and any messages, in the order of the config, so a job can use what an earlier one made.
- The results keep the folders that their documents are in.
- A link from one document to another in the job leads to its result.
- If any document fails, the others are still tried, to show every mistake, but the job writes nothing.
- Results of earlier runs are not deleted.
- With [an image for each page](plugins/png.md), each result has its page number in its name, in a zip file too.

## Combined documents

`mode: combined` makes one document of them all, after a list of contents, each starting on a new page.

- One that does not start with a level 1 heading gets one: its `title`, or else its file name.
- The `contents_depth` option of [PDF](plugins/pdf.md), [Word](plugins/docx.md), [HTML](plugins/html.md) or [PNG](plugins/png.md) says how many levels of headings the contents list.
- For a list of contents in a single document, or in one of those combined, use the [contents plugin](plugins/contents.md).
- The title, subtitle, author, date and language come from the job alone, as the documents may disagree.
