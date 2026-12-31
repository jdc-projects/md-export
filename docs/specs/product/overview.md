# Product overview

Turns a Markdown document into a polished file someone can read without Markdown tools. PDF is
the default, with Word, HTML and PNG beside it; the design allows more outputs, other diagram languages and other front ends.

## Principles

- **Works out of the box:** one download converts Markdown with Mermaid diagrams to PDF, with no
  browser, network or anything else to install.
- **Never quietly wrong:** a diagram that fails stops the conversion unless the user asks otherwise.
- **Extensible in any language:** a plugin is any program that speaks the contract.
- **Repeatable:** with the embedded fonts and a fixed date, the same input and config give the same
  bytes on one platform and the same appearance on all of them.

**Not part of it:** a server, an API and a desktop app, though the core allows for them, and input other than Markdown.

## Commands

| Command                                   | Does                                                                                                                                          |
| ----------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `md-export convert <input> [-o <output>]` | Converts one document; the output extension picks the format                                                                                  |
| `md-export run <job>`                     | Converts or combines the files of one of the config's [jobs](../architecture/configuration.md#jobs)                                           |
| `md-export`                               | Runs every job, or shows the help if there are none                                                                                           |
| `md-export designs`                       | [Lists, makes, previews and checks designs](../architecture/designs.md#names)                                                                 |
| `md-export plugins list`                  | Lists the plugins, and which are enabled                                                                                                      |
| `md-export plugins check`                 | Starts each enabled plugin and converts its sample, if it has one                                                                             |
| `md-export config check`                  | Validates the config and prints the effective values                                                                                          |
| `md-export trust add <directory>`         | Lets the config there add plugins; also `trust list` and `trust remove`                                                                       |
| `md-export install`                       | Installs [what the config uses](../architecture/configuration.md#plugins-from-git), as its lock file says: plugins, designs and fonts         |
| `md-export update`                        | Moves that to newer versions, and changes the lock file                                                                                       |
| `md-export upgrade`                       | [Upgrades](../operations/releases.md#upgrades) a copy that the install script installed; `--check` only says whether there is a newer version |
| `md-export docs`                          | Opens the documentation of this version, without a network                                                                                    |

`md-export plugins` and `md-export fonts` have an `install` and `update` of their own, for those alone.

**Upgrade is for md-export itself, update for what the config uses.**

`-` as input or output means stdin or stdout. Without `-o`, the output goes beside the
input, or to stdout for stdin. A renderer may write a file for each page instead, numbered. `--format` overrides the extension; with neither, the format is PDF. The formats are those of the enabled renderers, and any other is an error that lists them. Errors name the file, line
and cause. A failed conversion leaves any earlier output as it was. When several documents or jobs fail, the exit code is that of the first.

With `--watch`, `convert` and `run` do their work again whenever a file changes that they read or looked for, until Ctrl-C. Each time is like a new start, so the config and [trust](../architecture/configuration.md#safety) are read again. A failure does not end it. Of a plugin, only its manifest and script count, and what md-export writes itself never does.
It asks the file system a few times a second, as not every disk tells of changes, and looks for new files of a job less often if that takes long.
