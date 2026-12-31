---
description: The plugins that come with md-export, how to turn them on and set their options, and how to add others.
---

# Plugins

Everything md-export does to a document, or writes, is done by a plugin. There are two kinds:

| Kind          | Does                                                             | Comes with md-export                                                                                                                                                                                                                                       |
| ------------- | ---------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Transform** | Changes parts of a document, such as code blocks in one language | [Mermaid](mermaid.md) and, turned off at first, [callouts](callouts.md), [charts](charts.md), [contents](contents.md), [emoji](emoji.md), [includes](includes.md), [maths](maths.md), [numbering](numbering.md), [QR codes](qr.md) and [tables](tables.md) |
| **Renderer**  | Writes the finished document in a format                         | [HTML](html.md), [PDF](pdf.md), [PNG](png.md) and [Word](docx.md)                                                                                                                                                                                          |

```bash
md-export plugins list    # what there is, and what is enabled
md-export plugins check   # starts each, and converts its sample
```

## Turn on all of them

Of the transforms, only Mermaid is on at first, as the others give a meaning to text that has none on its own. What they read then stays as it is: `$x^2$` is those five characters, and a block of code in the language `vega-lite` is code. This turns on every one:

```yaml title="md-export.yaml"
version: 1
plugins:
  callouts: { enabled: true }
  charts: { enabled: true }
  contents: { enabled: true }
  emoji: { enabled: true }
  includes: { enabled: true }
  maths: { enabled: true }
  numbering: { enabled: true }
  qr: { enabled: true }
  tables: { enabled: true }
```

Take only the lines that you need, as each gives a meaning to more of what you write.

## Add one

A plugin is a folder, on your computer or in a [Git repository](#from-git). For one on your computer, give its `path` in the
[config](../config.md):

```yaml
version: 1
plugins:
  shout:
    path: ./plugins/shout
    options:
      ending: "!!"
```

The name must be the one in the plugin's own manifest. Plugins are programs with the same access to your files as you, so
[look at one before you use it](../safety.md).

## From Git

Name the repository, and what to use of it:

```yaml
version: 1
plugins:
  shout:
    git: https://github.com/someone/md-export-shout
    ref: 4f2c9a1be07d3c58a6f1e2d490b7c8a35e6d1f02
```

Then say that you trust its owner, and install it:

```bash
md-export trust add github.com/someone
md-export install
```

This lists what it will install, and asks first. You don't need Git.

- **`ref` is a commit, tag or branch.** A full commit is safest, as nobody can change what it leads to.
- **`md-export.lock`**, beside your config, records the exact commit, so that everybody gets the same. Keep it with the config, such
  as in version control.
- **`md-export update`** moves to where each tag or branch leads now.
- **`path`** is the plugin's folder in the repository, if it is not at the top.
- **For a private repository**, put an access token that can read it in `MD_EXPORT_TOKEN_github_com`. For another host, use its name,
  with `_` for each `.` or `:` and `__` for each `-`, such as `MD_EXPORT_TOKEN_gitlab_com`. md-export doesn't use the logins of your Git.

Converting never downloads anything. If a plugin isn't installed yet, md-export says so and stops.

Plugins are kept in `~/.local/share/md-export-plugins`, or on Windows in `%LOCALAPPDATA%\md-export\plugins`. You can delete that folder,
and install again what you still use.

To make your own, see [writing a plugin](writing.md).
