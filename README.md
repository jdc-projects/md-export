# <img src="website/static/img/logo.svg" alt="" height="36" align="top"> md-export

Converts Markdown to PDF, Word, HTML or PNG, in one download without a browser or LaTeX to install.

[Diagrams, charts, maths and callouts](https://md-export.jdc-projects.dev/plugins/) come with it, and so do [designs](https://md-export.jdc-projects.dev/designs/)
for the look of every format. [Plugins](https://md-export.jdc-projects.dev/plugins/#add-one) can add more, other formats too.

```bash
md-export convert document.md
```

It writes `document.pdf` beside the document, or `document.docx` with `--format docx`. **[The documentation](https://md-export.jdc-projects.dev)** has the rest:
options, converting many files at once, plugins, and what is new in each version. For AI agents, [`llms.txt`](https://md-export.jdc-projects.dev/llms.txt)
lists its pages in Markdown.

## Install

On macOS and Linux:

```bash
curl -fsSL https://github.com/jdc-projects/md-export/releases/latest/download/install.sh | sh
```

Or with [Homebrew](https://brew.sh), on either:

```bash
brew install jdc-projects/tap/md-export
```

Or with [`apt` or `dnf`](https://md-export.jdc-projects.dev/install/#with-apt) on Linux.

On Windows, in PowerShell:

```powershell
irm https://github.com/jdc-projects/md-export/releases/latest/download/install.ps1 | iex
```

Or with [Scoop](https://scoop.sh):

```powershell
scoop bucket add jdc-projects https://github.com/jdc-projects/scoop-bucket
scoop install jdc-projects/md-export
```

Or [in a container](https://md-export.jdc-projects.dev/install/#with-docker-or-podman), with nothing to install:

```bash
docker run --rm -v "$PWD:/work" ghcr.io/jdc-projects/md-export-cli convert report.md
```

[More about installing](https://md-export.jdc-projects.dev/install/) says what it needs and changes, and how to upgrade it,
remove it or install it by hand.

## Projects from others

A document never runs code, but plugins are programs, with the same access to your files as you. A project's config can only
add them [once you trust its folder](https://md-export.jdc-projects.dev/safety/).

## Working on md-export

Start with [local development](docs/runbooks/local-development.md) and [how it is designed](docs/README.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. md-export comes with
others' work under its own terms: fonts under [several licences](crates/md-export-text/fonts), Mermaid under the MIT
licence, and Bun under the MIT licence with parts under the [LGPL and others](https://bun.sh/docs/project/license). A release has
these, and those of the libraries it uses, in its `licences` folder.
