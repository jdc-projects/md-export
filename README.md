# md-export

Converts Markdown, including Mermaid diagrams, to other formats, starting with PDF.

```bash
md-export convert document.md
```

It writes `document.pdf` beside the document. `md-export --help` lists the rest. A `md-export.yaml` in the current directory
sets [options](docs/specs/architecture/configuration.md):

```yaml
version: 1
plugins:
  pdf:
    options:
      paper: us-letter
```

## Install

Download the archive for your computer from the [latest release](https://github.com/jdc-projects/md-export/releases/latest):

| Computer                    | Archive ends in                    |
| --------------------------- | ---------------------------------- |
| Mac with an Apple processor | `aarch64-apple-darwin.tar.gz`      |
| Mac with an Intel processor | `x86_64-apple-darwin.tar.gz`       |
| Linux, x86-64               | `x86_64-unknown-linux-gnu.tar.gz`  |
| Linux, ARM                  | `aarch64-unknown-linux-gnu.tar.gz` |
| Windows                     | `x86_64-pc-windows-msvc.zip`       |

On Linux it needs glibc 2.28 or later, which rules out Alpine.

Unpack it somewhere to keep, and leave its files together: md-export needs those beside it. Then either add the folder to
your `PATH`, or on macOS and Linux link to the program from a folder already there:

```bash
sudo ln -s "$PWD/md-export" /usr/local/bin/md-export
```

**On macOS**, the programs are not signed by Apple, so it refuses to open them if a browser downloaded the archive. To
allow them, run this on the unpacked folder:

```bash
xattr -dr com.apple.quarantine md-export-*/
```

To check that GitHub built an archive from this repository, run
`gh attestation verify <archive> --repo jdc-projects/md-export`.

## Projects from others

A document never runs code, but plugins are programs, with the same access to your files as you. A `md-export.yaml` in a
downloaded project can only add plugins once you have run `md-export trust add` on its folder, so look at them first.
[More about safety](docs/specs/architecture/configuration.md#safety).

## Documentation

See the [documentation](docs/README.md). To build md-export yourself, start with
[local development](docs/runbooks/local-development.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. md-export comes with
others' work under its own terms: fonts under [several licences](crates/md-export-text/fonts), Mermaid under the MIT
licence, and Bun under the MIT licence with parts under the [LGPL and others](https://bun.sh/docs/project/license). A release has
them all in its `licences` folder.
