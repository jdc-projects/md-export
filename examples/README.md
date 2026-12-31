# Examples

Documents that show what md-export can do. [The website](https://md-export.jdc-projects.dev/trunk/examples/) shows what they look like.

| Folder      | Shows                                                                       |
| ----------- | --------------------------------------------------------------------------- |
| `report/`   | Contents, a chart and a table from CSV files, footnotes, a page on its side |
| `design/`   | Mermaid diagrams, callouts, code, tasks                                     |
| `handbook/` | Several files as one document, with links between them, and a QR code       |
| `paper/`    | Formulas, and text and code from other files                                |
| `designs/`  | One document in each design, and in a design of one's own                   |
| `cards/`    | A plugin of one's own, in a config of its own, as a plugin is a program     |

From the top of the repository, these make them all in `examples/out`:

```bash
md-export --config examples/md-export.yaml
md-export --config examples/designs/md-export.yaml
md-export --config examples/cards/md-export.yaml
```

- **The people, places and figures are made up.**
- **Every plugin and every design that comes with md-export is in one of them**, or `website/tests/examples.test.ts` fails and names it.
