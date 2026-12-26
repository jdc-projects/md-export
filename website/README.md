# Website

The documentation at https://md-export.jdc-projects.dev, made with [Docusaurus](https://docusaurus.io).
`mise run website-start` shows it as you edit.

| Path              | Holds                                                                       |
| ----------------- | --------------------------------------------------------------------------- |
| `docs/`           | The docs of `trunk`                                                         |
| `versioned_docs/` | Those of each released minor version; the newest is what visitors see first |
| `tests/`          | Checks that `docs/` is true of the program, as part of `mise run test`      |

- **A correction to a released version** goes in its copy, and in `docs/` if it still applies.
- **A code block with a title is a file.** The tests write each page's in order, convert those in Markdown and check the
  configs, so they must work.
- **`mise run approve`** updates `docs/reference/commands.md` and the picture of the example, which are made from the program.
- **Keep to plain Markdown**, so that the pages could move to another tool.
- **`overrides` in `package.json`** replace libraries that have known faults, until Docusaurus itself does.
