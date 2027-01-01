---
description: How to convert documents and run jobs from the command line, and what the warnings and exit codes of md-export mean.
---

# Command line

The [command reference](reference/commands.md) lists every command and option. This page is about how to use them.

## Convert a document

```bash
md-export convert notes.md                 # writes notes.pdf beside it
md-export convert notes.md -o final.pdf    # in a folder that exists
cat notes.md | md-export convert - > notes.pdf
```

- `-` as the input means standard input, and as the output standard output. From standard input, the result goes to
  standard output unless `-o` says otherwise.
- The output's extension picks the format, and `--format` overrides it. With neither, it is PDF. The formats are those of
  the [renderers](plugins/index.md) that are enabled.
- `--set version=2.7` gives a [variable](variables.md) a value, for jobs too.
- A conversion that fails leaves an earlier output as it was.

## Run jobs

[Jobs](jobs.md) in the config convert sets of files:

```bash
md-export run handbook   # one job
md-export                # all of them
```

## What it says

In a terminal, work of more than half a second shows how far it is:

```text
Converting  ██████████░░░░░░░░░░  7 of 14  handbook/baking.md
```

In the end, md-export says what it made, where, and how long that took:

```text
Converted hello.md to hello.pdf in 0.1 s
Converted 14 files in 7 jobs in 3.9 s, in out/
```

Scripts and logs only get warnings and errors, and `--quiet` does the same in a terminal. All of this goes to standard error, never into a document on standard output.

## Convert while you write

```bash
md-export convert report.md -o report.html --watch
md-export run handbook --watch
```

With `--watch`, md-export converts again whenever you save the document, or anything that it uses: pictures, [included files](plugins/includes.md), the [config](config.md) and the [design](designs.md). For a [job](jobs.md), that includes files that are new or gone, and all of the job runs again. A mistake does not end it: the last good output stays until you have put it right. Ctrl-C ends it.

A PDF viewer or browser may need to load the file again to show the change. A change to the manifest or script of a [plugin](plugins/index.md) counts too, but for its other files, start md-export again.

## Read these docs offline

```bash
md-export docs          # opens them in your browser
md-export docs --path   # only prints where they are
```

They are one page that comes with md-export, so they are always those of the version you have. It opens in the browser that `BROWSER`
names, or else in the program your system opens web pages with.

## Warnings and errors

Both go to standard error, with the file and line:

```text
 WARN b.md: line 3: remote image is not fetched: https://example.com/a.png
ERROR c.md: line 3: mermaid: Expected a node id, got the end of the text.
```

- **`--strict`** makes any warning a failure, which is useful [in CI](ci.md).
- **`-v`** shows how long each stage takes, and `-vv` more, including what plugins write to their logs.
- **`--log-format json`** writes one JSON object for each message, for other programs to read. One with level `INFO` says what was converted, if anything was.

| Exit code | Meaning                                                                    |
| --------- | -------------------------------------------------------------------------- |
| 0         | Done, perhaps with warnings                                                |
| 1         | The document could not be converted, or md-export not upgraded             |
| 2         | Wrong arguments or config                                                  |
| 3         | A plugin is missing or broken, such as in its manifest, or ran out of time |

When several documents or jobs fail, the exit code is that of the first.

## The same file every time

A PDF holds the time it was made. Fix that, and the same input gives exactly the same bytes on one platform, and the same
appearance on all of them. Either give the document a `date` in its [front matter](front-matter.md), or set
[`SOURCE_DATE_EPOCH`](https://reproducible-builds.org/docs/source-date-epoch/):

```bash
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct) md-export convert notes.md
```

## Environment variables

| Variable                     | Meaning                                                                                                                                                                                          |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `MD_EXPORT_CONFIG`           | The [config file](config.md#where-it-looks), if there is no `--config`. A relative path needs [trust](safety.md) to add plugins                                                                  |
| `MD_EXPORT_TOKEN_github_com` | An access token for [plugins and designs in private repositories](plugins/index.md#from-git) there                                                                                               |
| `MD_EXPORT_CERTIFICATES`     | A PEM file of more certificates to accept when installing plugins, designs and fonts, such as those of a company's proxy                                                                         |
| `HTTPS_PROXY`, `NO_PROXY`    | The proxy for installing, updating and upgrading, and the hosts that need none. `ALL_PROXY` works too, and so do the names in small letters. Without them, the proxy of macOS or Windows applies |
| `MD_EXPORT_NO_UPGRADE_CHECK` | Anything, such as `1`, to never look for a [newer version](install.md#hear-of-a-newer-version)                                                                                                   |
| `BROWSER`                    | The program that `md-export docs` opens the docs with: a name or full path, without arguments                                                                                                    |
| `MD_EXPORT_GOOGLE_FONTS`     | An `https://` address to install [fonts](fonts.md#from-google-fonts) from instead, such as a mirror                                                                                              |
| `SOURCE_DATE_EPOCH`          | The date of documents that have none, in seconds since 1970, UTC                                                                                                                                 |
