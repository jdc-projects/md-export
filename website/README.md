# Website

The documentation at https://md-export.jdc-projects.dev, made with [Docusaurus](https://docusaurus.io).
`mise run website-start` shows it as you edit.

| Path                          | Holds                                                                                                          |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------- |
| `docs/`                       | The docs of `trunk`                                                                                            |
| `versioned_docs/`             | Those of each released minor version; the newest is what visitors see first                                    |
| `pictures.mts`                | Makes the icons and the picture for shared links from [the logo](../docs/specs/operations/website.md#logo)     |
| `quote.mts`, `put-quotes.mts` | Puts in the files that pages quote, for the website, its pages for AI agents, and the docs of a new version    |
| `check-build.mts`             | Checks what the build writes for AI agents and search engines, and its pictures, as part of `mise run website` |
| `tests/`                      | Checks that `docs/` is true of the program, as part of `mise run test`                                         |

- **A released version's docs** change only in ways that are [true of that release](../docs/specs/operations/website.md#released-versions).
  New features go in `docs/` alone.
- **Each page has a `description`** in its front matter: one sentence that makes sense alone, of 160 characters at most. Search
  results and link previews show it. A `search_title` there replaces its heading in them, if
  that does not say enough alone. It is plain words, without `:`, `&` or quotes.
- **A code block with a title is a file.** The tests write each page's in order, convert those in Markdown and check the
  configs, so they must work.
- **A file of this repository is quoted, not copied**, with an [`include` block](docs/plugins/includes.md) on a line of its own that gives its `file` and, if need be, `lang`.
  Each page then shows it as it is now; while you edit, save the page to see a change to the file. If it is not in `examples/`, add it to the `paths` of `.github/workflows/website.yml`.
- **`mise run approve`** updates `docs/reference/commands.md` and the pictures of documents and fonts, which are made from the program.
- **Keep to plain Markdown**, so that the pages could move to another tool.
- **`overrides` in `package.json`** replace libraries that have known faults, until Docusaurus itself does.
