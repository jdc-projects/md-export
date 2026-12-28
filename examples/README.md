# Examples

Documents that show what md-export can do. [The website](https://md-export.jdc-projects.dev/trunk/examples/) shows what they look like.

| Folder      | Shows                                                                   |
| ----------- | ----------------------------------------------------------------------- |
| `report/`   | Contents, a chart and a table from CSV files, footnotes                 |
| `design/`   | Mermaid diagrams, callouts, code, tasks                                 |
| `handbook/` | Several files as one document, with links between them                  |
| `paper/`    | Formulas, and text and code from other files                            |
| `cards/`    | A plugin of one's own, in a config of its own, as a plugin is a program |

From the top of the repository, these make them all in `examples/out`:

```bash
md-export --config examples/md-export.yaml
md-export --config examples/cards/md-export.yaml
```

- **The people, places and figures are made up.**
- **Every plugin that comes with md-export is in one of them**, or `website/tests/examples.test.ts` fails and names it.
