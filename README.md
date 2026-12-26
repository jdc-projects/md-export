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

On macOS and Linux:

```bash
curl -fsSL https://raw.githubusercontent.com/jdc-projects/md-export/trunk/scripts/install.sh | MD_EXPORT_VERSION=1.0.0 sh
```

On Windows, in PowerShell:

```powershell
try { $env:MD_EXPORT_VERSION = '1.0.0'; irm https://raw.githubusercontent.com/jdc-projects/md-export/trunk/scripts/install.ps1 | iex } finally { $env:MD_EXPORT_VERSION = $null }
```

Not yet on Windows for ARM, which md-export supports from 1.1.0.

This installs md-export 1.0.0 for you alone, with no need of an administrator:

| System          | Folder                              | On your `PATH`                                           |
| --------------- | ----------------------------------- | -------------------------------------------------------- |
| macOS and Linux | `~/.local/share/md-export`          | A link in `~/.local/bin`; if that is not, it says so     |
| Windows         | `%LOCALAPPDATA%\Programs\md-export` | The folder `current` in it, which the script adds itself |

Use md-export only through these, as an update deletes the folder of the old version.

It needs macOS 13 or later on an Apple processor, or on Linux glibc 2.28 or later, which rules out Alpine. For Macs with an Intel processor, 1.0.0 is the last version. It stops if md-export is already
installed another way.

**To read the script first**, download it from the same address, then run your copy:

```bash
curl -fsSLO https://raw.githubusercontent.com/jdc-projects/md-export/trunk/scripts/install.sh
less install.sh
MD_EXPORT_VERSION=1.0.0 sh install.sh
```

```powershell
irm https://raw.githubusercontent.com/jdc-projects/md-export/trunk/scripts/install.ps1 -OutFile install.ps1
notepad install.ps1
$env:MD_EXPORT_VERSION = '1.0.0'; powershell -ExecutionPolicy Bypass -File install.ps1; $env:MD_EXPORT_VERSION = $null
```

**To update**, run `md-export update`. It leaves your config, trusted folders and plugins alone. Versions before 1.1.0 cannot
do this: run the command above again with the number of a [newer release](https://github.com/jdc-projects/md-export/releases).

**To remove it**, delete what it made. This leaves your config and the list of folders you trust. On macOS and Linux (if
you set `XDG_DATA_HOME`, the second folder is in there instead):

```bash
rm -r ~/.local/bin/md-export ~/.local/share/md-export
```

On Windows, then also remove its entry from `Path`, [as below](#by-hand):

```powershell
cmd /c "rmdir /s /q `"$env:LOCALAPPDATA\Programs\md-export`""
```

### By hand

Download the archive for your computer from the [latest release](https://github.com/jdc-projects/md-export/releases/latest):

| Computer                                                                                 | Archive ends in                    |
| ---------------------------------------------------------------------------------------- | ---------------------------------- |
| Mac with an Apple processor                                                              | `aarch64-apple-darwin.tar.gz`      |
| Mac, Intel (only [1.0.0](https://github.com/jdc-projects/md-export/releases/tag/v1.0.0)) | `x86_64-apple-darwin.tar.gz`       |
| Linux, x86-64                                                                            | `x86_64-unknown-linux-gnu.tar.gz`  |
| Linux, ARM                                                                               | `aarch64-unknown-linux-gnu.tar.gz` |
| Windows, x86-64                                                                          | `x86_64-pc-windows-msvc.zip`       |
| Windows, ARM (from 1.1.0)                                                                | `aarch64-pc-windows-msvc.zip`      |

Unpack it somewhere to keep, and leave its files together: md-export needs those beside it.

**On macOS**, the programs are not signed by Apple, so it refuses to open them if a browser downloaded the archive. To
allow them, run this in a terminal in the unpacked folder, before you first open them. If macOS has already refused,
unpack the archive again first.

```bash
xattr -dr com.apple.quarantine .
```

**On macOS and Linux**, link to the program from a folder on your `PATH`, again in the unpacked folder:

```bash
sudo mkdir -p /usr/local/bin
sudo ln -s "$PWD/md-export" /usr/local/bin/md-export
```

**On Windows**, search the Start menu for "environment variables", choose "Edit environment variables for your account",
and add the folder that holds `md-export.exe` to `Path`. Then open a new terminal.

To check that GitHub built an archive from this repository, run
`gh attestation verify <archive> --repo jdc-projects/md-export`.

### Newer versions

However you installed it, `md-export update --check` says whether there is a newer version, and how to get it. md-export
uses the network only when you run `update`.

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
these, and those of the Rust libraries, in its `licences` folder.
