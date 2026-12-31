---
description: What to do when md-export does not install, stops with an error or gives a document that looks wrong.
---

# Troubleshooting

The [exit code](command-line.md#warnings-and-errors) says what kind of problem it was. `-vv` shows more about it.

## Installing

**`md-export: command not found`**, or "not recognized" on Windows: open a new terminal. If it stays, the folder is not on
your `PATH`. The install script prints the line to add.

**It cannot download, behind a company's proxy:** set `HTTPS_PROXY`, and perhaps `MD_EXPORT_CERTIFICATES`. See [environment variables](command-line.md#environment-variables).

**macOS says that it cannot check the program for malware.** The programs are not signed by Apple. The
[install command](install.md#with-one-command) avoids this. For an archive from a browser, see
[installing by hand](install.md#by-hand).

**`GLIBC_2.28' not found`** on Linux: the system is too old, or is Alpine. See [what it needs](install.md).

**`md-export docs` opens a page that is not found**, on Linux: a browser that was installed as a snap, such as Ubuntu's
Firefox, cannot read hidden or system folders. Copy the page to one of yours: `cp "$(md-export docs --path)" ~/md-export-docs.html`.

## Converting

**`image …: not found`, or outside the folder:** images must be in the document's folder or those inside it. Allow another
with `--image-root`.

**`remote image is not fetched`:** md-export never uses the network for a document. Download the image and link to the file.

**A diagram stops the conversion.** The message gives the line in your document. To carry on, and show the source of a
broken diagram instead, set `on_error: warn` in the [config](config.md#settings).

**Characters in a PDF come out as boxes, or there is a warning about fonts:** no font that comes with md-export has them. Name
one that does in your config, such as `fonts: [Noto Sans JP]`. See [other languages](fonts.md#other-languages).

**A formula, callout, chart or emoji name stays as text:** its plugin is off until you [turn it on](plugins/index.md#turn-on-all-of-them).

**`not text in UTF-8`:** the document has another encoding, such as UTF-16 or that of an older Windows program. Save it again as UTF-8, which most editors offer in "Save as".

**`there is no directory`:** `convert` does not make the folder of its output, so make it first. A [job](jobs.md) makes its own.

**A link to another document leads nowhere:** `convert` keeps it as it is, to the Markdown file. Convert both in one [job](jobs.md#results), and it leads to the result.

**Code has no colours:** name its language after the backticks. [Not every language](markdown.md#colours-of-code) has them.

**`cannot write .epub`:** only PDF, Word, HTML and PNG come with md-export. Another format needs a [plugin](plugins/index.md).

## Config and plugins

**`unknown; expected one of`:** a misspelt setting. `md-export config check` checks the rest too.

**`this directory is not trusted`:** the project's config adds a plugin. See [safety](safety.md#trust-a-folder).

**`… is not trusted; if you trust its programs`:** the config takes a plugin from Git. See [safety](safety.md#trust-an-owner).

**`not installed; run md-export install`:** the plugin, design or font was never downloaded on this computer, or the `git` or `ref` has
changed. See [plugins from Git](plugins/index.md#from-git), [designs from Git](designs.md#for-several-projects) and [fonts from Google Fonts](fonts.md#from-google-fonts).

**`no font named … here`:** the font is not on this computer. If it is from Google Fonts, add its name to
[`fonts`](fonts.md#from-google-fonts) and run `md-export install`.

**A plugin ran out of time:** give it a longer `timeout` in the [config](config.md#settings).

## Still stuck?

[Open an issue](https://github.com/jdc-projects/md-export/issues) with what you ran, what it said and
`md-export --version`.
