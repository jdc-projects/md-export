---
description: Every setting of md-export's config file, in YAML or TOML, and where md-export looks for it.
---

# Config file

Everything has a default, so you only need a config to change something. It can be YAML or TOML, with the same settings:

```yaml title="md-export.yaml"
version: 1
on_error: warn
plugins:
  pdf:
    options:
      paper: a5
      margin: 15mm
```

```toml title="same.toml"
version = 1
on_error = "warn"

[plugins.pdf.options]
paper = "a5"
margin = "15mm"
```

An unknown setting is an error, so a misspelt one never goes unnoticed. Relative paths start from the config file's folder.

## Settings

| Setting              | Meaning                                                                                                                                          |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `version`            | Always `1`, and required                                                                                                                         |
| `on_error`           | What to do when part of a document fails, such as a diagram: `fail`, the default, or `warn`, which leaves its source there                       |
| `picture_resolution` | How many pixels [a large picture](markdown.md#images) keeps for each inch, `300` by default, or `original` for all of them                       |
| `design`             | [How documents look](designs.md) in every format, such as `modern`                                                                               |
| `fonts`              | Names of [fonts from Google Fonts](fonts.md#from-google-fonts), for `font` options to use                                                        |
| `variables`          | [Values](variables.md) for `{{name}}` in documents and jobs                                                                                      |
| `plugins`            | Settings for each plugin, by its name                                                                                                            |
| `jobs`               | [Sets of files to convert](jobs.md)                                                                                                              |
| `upgrade_check`      | `false` never looks for a [newer version](install.md#hear-of-a-newer-version). In your own config or the computer's, it counts for every project |

Each plugin, whether it comes with md-export or not, has these:

| Setting      | Meaning                                                                                                                                                                                                                  |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `options`    | The plugin's own options, such as those of [PDF](plugins/pdf.md) and [Mermaid](plugins/mermaid.md)                                                                                                                       |
| `enabled`    | `false` turns it off                                                                                                                                                                                                     |
| `git`, `ref` | Or its [Git repository](plugins/index.md#from-git), and the commit, tag or branch. `path` is then its folder in there                                                                                                    |
| `path`       | Its folder, for a plugin that does not come with md-export                                                                                                                                                               |
| `priority`   | A whole number, `0` by default. Plugins that change the document run from the highest to the lowest. If two write the same format, the higher one does. Two that want the same code blocks or format need different ones |
| `timeout`    | How long it may take, such as `90s` or `5m`, up to 24 hours. The default is `60s`, or `10m` for our renderers                                                                                                            |

## Where it looks

The first of these that exists applies. The rest are ignored, not merged, but for `upgrade_check`.

| Order | Config   | Where                                                                                             |
| ----- | -------- | ------------------------------------------------------------------------------------------------- |
| 1     | Named    | `--config`, or else `MD_EXPORT_CONFIG`                                                            |
| 2     | Project  | The current folder                                                                                |
| 3     | User     | `$XDG_CONFIG_HOME/md-export`, by default `~/.config/md-export`; on Windows, `%APPDATA%\md-export` |
| 4     | Computer | `/etc/md-export`; on Windows, `%ProgramFiles%\md-export`                                          |

A named config can have any name that ends in `.yaml`, `.yml` or `.toml`. The others are called `md-export.yaml`,
`md-export.yml` or `md-export.toml`, and two in the same folder are an error.

## Check it

```bash
md-export config check
```

This finds mistakes, and shows which file applies, and every value with where it came from. It starts the enabled plugins,
so that they can check their options. An option that follows your [design](designs.md) is shown as a comment.

## YAML slips

YAML is read strictly, to catch what is easy to get wrong:

- An empty value is an error. `lineColor: #ff0000` is empty, as `#` starts a comment, so put colours in quotes.
- `yes`, `no`, `0755` and `1_000` are text, not true, false or numbers.
- Anchors, aliases, `<<`, custom tags and repeated keys are errors.
