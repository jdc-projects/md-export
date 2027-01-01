---
description: What md-export lets a document or a plugin do, and what to check before you trust somebody else's project.
---

# Safety

It is safe to convert a document from somebody else, but look at a project's plugins before you trust it.

- **A document never runs code.** Nothing in its text or front matter can add, configure or change a plugin.
- **Nothing is fetched for a document.** md-export only uses the network when you run `md-export install`, `md-export update` or
  `md-export upgrade`, or the same for plugins or fonts alone, and once a day in a terminal to [look for a newer version](install.md#hear-of-a-newer-version), which you can turn off.
- **A document can only show images from its own folder**, or those inside it, unless you allow another with `--image-root`.
  If you turn on [charts](plugins/charts.md), [includes](plugins/includes.md) or [tables](plugins/tables.md), it can also show other files there, so leave them off for documents that you do
  not trust.

## Plugins are programs

A plugin can do whatever you can: read your files, and use the network. It does not run in a sandbox. Only a config can add
one, so what matters is whose config it is:

| Config                                                                  | Can add plugins      |
| ----------------------------------------------------------------------- | -------------------- |
| One you name with `--config`, or an absolute path in `MD_EXPORT_CONFIG` | Yes, as you chose it |
| Your own, or the computer's                                             | Yes                  |
| The one in the current folder, such as that of a downloaded project     | Only if you trust it |

Until you do, md-export stops before it starts anything:

```text
ERROR md-export.yaml: plugins.shout.path: adds a program, but this directory is not trusted; if you trust what it holds, run `md-export trust add .`
```

A plugin [from Git](plugins/index.md#from-git) is different: whichever config names it, you must trust its owner. If you no longer do, it
stops working at once.

The plugins that come with md-export need no trust, and nor do configs that only set options or jobs.

[Fonts](fonts.md#from-google-fonts) need no trust either, as they are not programs, and only come from Google Fonts. Nor do [designs](designs.md), as they are only settings and a logo.

## Trust an owner

```bash
md-export trust add github.com/someone
md-export trust remove github.com/someone
```

- That covers **all repositories of that owner**, now and later. To trust only one, add `github.com/someone/their-plugin`.
- `github.com/jdc-projects`, where md-export is from, is trusted from the start. You can remove it.

## Trust a folder

```bash
md-export trust add .        # the current folder
md-export trust list
md-export trust remove .
```

- Look at the plugins first. The folder **stays trusted when its files change**, such as after `git pull`.
- Only that folder is trusted, not those inside it.
- The list is yours alone, in `trust.json` in the folder of your [user config](config.md#where-it-looks).

## Report a security problem

[Report it privately](https://github.com/jdc-projects/md-export/security/advisories/new) on GitHub, not in a public issue.
