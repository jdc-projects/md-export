# Product overview

Turns a Markdown document into a polished file someone can read without Markdown tools. PDF comes
first; the design allows other outputs, other diagram languages and other front ends.

## Principles

- **Works out of the box:** one binary converts Markdown with Mermaid diagrams to PDF, with no
  browser, runtime or network.
- **Never quietly wrong:** a diagram that fails stops the conversion unless the user asks otherwise.
- **Extensible in any language:** a plugin is any program that speaks the contract.
- **Repeatable:** the same input, config and date give the same output on every platform.

## Version 1

| In                                                                 | Out                                                       |
| ------------------------------------------------------------------ | --------------------------------------------------------- |
| CLI on macOS, Linux and Windows                                    | Web server, API or desktop app (the core allows for them) |
| CommonMark, GitHub Flavored Markdown (GFM) and front matter        | Other input languages, maths                              |
| Mermaid diagrams                                                   | Other diagram languages, except through plugins           |
| PDF: page numbers, bookmarks, highlighted code, accessibility tags | CSS themes and raw HTML, except through a renderer plugin |
| One config file for styling, behaviour and plugins                 | Installing plugins or their runtimes                      |

## Commands

| Command                                   | Does                                                         |
| ----------------------------------------- | ------------------------------------------------------------ |
| `md-export convert <input> [-o <output>]` | Converts one document; the output extension picks the format |
| `md-export plugins list`                  | Lists built-in and configured plugins                        |
| `md-export plugins check`                 | Runs each configured plugin on a small sample                |
| `md-export config check`                  | Validates the config and prints the effective values         |

`-` as input or output means stdin or stdout. Errors name the file, line and cause.
