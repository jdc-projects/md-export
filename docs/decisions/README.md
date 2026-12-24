# Decision records

Write one when several options were considered. Records are immutable: to change a decision, or to
settle an `open` one, add a new record that supersedes it and update the index here.

Format: **State** (`open`, `decided` or `superseded`), **Context**, **Decision** (when decided),
**Options** with pros and cons.

| #                                | Decision                                     | State                                          |
| -------------------------------- | -------------------------------------------- | ---------------------------------------------- |
| [0001](0001-licence.md)          | MIT or Apache-2.0                            | decided                                        |
| [0002](0002-language.md)         | Rust                                         | decided                                        |
| [0003](0003-pdf-engine.md)       | Typst for PDF                                | decided                                        |
| [0004](0004-mermaid.md)          | `merman` for Mermaid                         | superseded by [0010](0010-official-mermaid.md) |
| [0005](0005-plugin-model.md)     | Plugins as separate programs exchanging JSON | decided                                        |
| [0006](0006-document-model.md)   | mdast as the document model                  | decided                                        |
| [0007](0007-markdown-parser.md)  | Markdown parser                              | superseded by [0011](0011-comrak.md)           |
| [0008](0008-black-box-tests.md)  | Black-box tests in a separate Rust crate     | decided                                        |
| [0009](0009-tool-versions.md)    | `mise` for tools and tasks                   | decided                                        |
| [0010](0010-official-mermaid.md) | Official Mermaid, in QuickJS                 | decided                                        |
| [0011](0011-comrak.md)           | `comrak` as the Markdown parser              | decided                                        |
| [0012](0012-fonts.md)            | Embedded fonts                               | decided                                        |
