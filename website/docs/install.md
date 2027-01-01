---
description: Install, update or remove md-export on macOS, Linux and Windows, with one command, a package manager or by hand.
---

# Install

| System  | Needs                                                                                                                                   |
| ------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| macOS   | macOS 13 or later on an Apple processor. For Intel, [1.0.0](https://github.com/jdc-projects/md-export/releases/tag/v1.0.0) was the last |
| Linux   | glibc 2.28 or later, such as Debian 10, Ubuntu 20.04 or Red Hat Enterprise Linux 8. Alpine does not have it                             |
| Windows | x86-64 or ARM                                                                                                                           |

## With one command

On macOS and Linux:

```bash
curl -fsSL https://github.com/jdc-projects/md-export/releases/latest/download/install.sh | sh
```

On Windows, in PowerShell:

```powershell
irm https://github.com/jdc-projects/md-export/releases/latest/download/install.ps1 | iex
```

This installs the latest version for you alone, and needs no administrator:

| System          | Folder                              | On your `PATH`                                           |
| --------------- | ----------------------------------- | -------------------------------------------------------- |
| macOS and Linux | `~/.local/share/md-export`          | A link in `~/.local/bin`; if that is not, it says so     |
| Windows         | `%LOCALAPPDATA%\Programs\md-export` | The folder `current` in it, which the script adds itself |

Use md-export only through these, as an update deletes the folder of the old version. The script stops if md-export is
already installed another way.

**For a certain version**, put it in the address: `releases/download/v2.9.1/install.sh` instead of
`releases/latest/download/install.sh`.

### Read the script first

```bash
curl -fsSLO https://github.com/jdc-projects/md-export/releases/latest/download/install.sh
less install.sh
sh install.sh
```

```powershell
irm https://github.com/jdc-projects/md-export/releases/latest/download/install.ps1 -OutFile install.ps1
notepad install.ps1
powershell -ExecutionPolicy Bypass -File install.ps1
```

## With Homebrew

On macOS and Linux, if you have [Homebrew](https://brew.sh):

```bash
brew install jdc-projects/tap/md-export
```

Use this full name, as it also tells Homebrew to trust this formula. `brew update`, then `brew upgrade md-export` updates it, and
`brew uninstall md-export` removes it. Use Homebrew or the script, not both.

## With Scoop

On Windows, if you have [Scoop](https://scoop.sh):

```powershell
scoop bucket add jdc-projects https://github.com/jdc-projects/scoop-bucket
scoop install jdc-projects/md-export
```

`scoop update`, then `scoop update md-export` updates it, and `scoop uninstall md-export` removes it. Use Scoop or the script, not both.

## With apt

On Debian 12, Ubuntu 22.04 or later, and systems made from them:

```bash
sudo curl -fsSLo /etc/apt/sources.list.d/md-export.sources https://md-export.jdc-projects.dev/linux/md-export.sources
sudo apt update
sudo apt install md-export
```

It then updates with the rest of your system, or alone with:

```bash
sudo apt update
sudo apt install md-export
```

This removes it, and where it came from:

```bash
sudo apt remove md-export
sudo rm /etc/apt/sources.list.d/md-export.sources
```

## With dnf

On Fedora, and Red Hat Enterprise Linux 8 or later and systems like it:

```bash
sudo curl -fsSLo /etc/yum.repos.d/md-export.repo https://md-export.jdc-projects.dev/linux/md-export.repo
sudo dnf install md-export
```

The first time, it asks whether to trust our key, which ends in `8CD9 FE9C F5DC C457`. It then updates with the rest of your system, or
alone with:

```bash
sudo dnf upgrade --refresh md-export
```

This removes it, and where it came from:

```bash
sudo dnf remove md-export
sudo rm /etc/yum.repos.d/md-export.repo
```

Use one of these or the script, not both. The packages are also files of each
[release](https://github.com/jdc-projects/md-export/releases), but are not signed one by one: `apt` and `dnf` check them against our signed list.

## With Docker or Podman

The image `ghcr.io/jdc-projects/md-export-cli` has md-export and what it needs, for x86-64 and ARM. This converts a file in the current folder:

```bash
docker run --rm -v "$PWD:/work" ghcr.io/jdc-projects/md-export-cli convert report.md
```

With no more than the name of the image, it runs the [jobs](jobs.md) of the config there. In PowerShell, write `${PWD}` for `$PWD`. For Podman, write `podman` for `docker`.

- **With Docker on Linux**, add `--user "$(id -u):$(id -g)"`, or what it writes belongs to `root`.
- **For a certain version**, add it: `md-export-cli:2.9.1`. `:2.9` and `:2` are the newest of those, and get a newer one with `docker pull`.
- **Plugins from Git, their trust and fonts from Google Fonts** are in `/home`. Keep that in a volume between runs, always with the same `--user`:

  ```bash
  docker run --rm -it -v "$PWD:/work" -v md-export:/home ghcr.io/jdc-projects/md-export-cli install
  ```

- **To trust the plugins in a project**, mount it at a path of its own instead of `/work`, or you would trust every project that you use there. Use the same path each time:

  ```bash
  docker run --rm -v "$PWD:/projects/report" -w /projects/report -v md-export:/home ghcr.io/jdc-projects/md-export-cli trust add .
  ```

- **It is small**, about 140 MB to download and up to 300 MB on disk, as there is nothing else in it: no shell, no package manager, no fonts but [those of md-export](fonts.md) and
  no offline docs. A plugin that needs Python or another program cannot run there. To add one, copy `/usr/lib/md-export` from it into an image of your own that has glibc.

## Upgrade

```bash
md-export upgrade
```

It leaves your config, trusted folders and plugins alone. Before 2.0, this command was
`md-export update`, which now updates [what your config uses](plugins/index.md#from-git). Version 1.0.0 has neither: run the install command again.

`md-export upgrade --check` only says whether there is a newer version, however you installed md-export. Neither needs any
other program.

### Hear of a newer version

If you convert something in a terminal and there is a newer version, md-export says so in a line at the end, with how to get it.

- **It asks GitHub at most once a day**, for the address of the newest release. That tells GitHub which version of md-export asks, and
  nothing about you or your documents beyond your internet address.
- **It waits a second at most**, and without a network it converts all the same.
- **It never asks** if what it prints goes anywhere but to a terminal, if `CI` is set, in the container image, or with `--quiet` or `--log-format json`.

To turn it off, set `MD_EXPORT_NO_UPGRADE_CHECK=1`, or put this in [your own config](config.md#where-it-looks) or that of a project:

```yaml
version: 1
upgrade_check: false
```

## Remove

This leaves your config, the list of folders you trust, and a small file in `~/.cache/md-export`, or on Windows in `%LOCALAPPDATA%\md-export\cache`. On macOS and Linux (if you set `XDG_DATA_HOME`, the second
folder is in there instead):

```bash
rm -r ~/.local/bin/md-export ~/.local/share/md-export
```

On Windows, then also remove its entry from `Path`, [as below](#by-hand):

```powershell
cmd /c "rmdir /s /q `"$env:LOCALAPPDATA\Programs\md-export`""
```

## By hand

Download the archive for your computer from the [latest release](https://github.com/jdc-projects/md-export/releases/latest):

| Computer                    | Archive ends in                    |
| --------------------------- | ---------------------------------- |
| Mac with an Apple processor | `aarch64-apple-darwin.tar.gz`      |
| Linux, x86-64               | `x86_64-unknown-linux-gnu.tar.gz`  |
| Linux, ARM                  | `aarch64-unknown-linux-gnu.tar.gz` |
| Windows, x86-64             | `x86_64-pc-windows-msvc.zip`       |
| Windows, ARM                | `aarch64-pc-windows-msvc.zip`      |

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

### Check where it came from

GitHub records that it built each archive from this repository. To check yours with the
[GitHub CLI](https://cli.github.com):

```bash
gh attestation verify <archive> --repo jdc-projects/md-export
gh attestation verify oci://ghcr.io/jdc-projects/md-export-cli:2.9.1 --repo jdc-projects/md-export
```
