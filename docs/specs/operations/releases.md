# Releases

| Platform | Architectures |
| -------- | ------------- |
| macOS    | arm64, x86-64 |
| Linux    | arm64, x86-64 |
| Windows  | arm64, x86-64 |

- Semantic versioning. The plugin contract and config carry versions of their own.
- A version tag builds, tests and publishes an archive for each platform to GitHub Releases, with checksums and
  build provenance. Each holds the [whole folder](../architecture/overview.md#installation), and every test runs against
  that folder once unpacked. A version such as `1.2.0-rc.1` is a pre-release.
- It also has the two [install scripts](../architecture/overview.md#install-scripts), covered by the same checksums and
  provenance. Each installs the release it came with, so the address of the latest release gives the latest version.
  Publishing needs them to have installed, updated and removed the archives on every system they support.
- macOS archives need macOS 13 or later, as Bun does. Windows archives need nothing installed.
- Linux archives need glibc 2.28 or later, as in Debian 10, Ubuntu 20.04 and Red Hat Enterprise Linux 8. x86-64 archives of every platform hold the Bun that needs no recent processor.
- Each release includes the plugin JSON Schemas and third-party licences, including those of Mermaid, Bun and the
  embedded fonts.
- Download size is recorded per release. One over the limit in the release workflow blocks it, until a pull request
  raises the limit and says why.

## Updates

`md-export update` runs the [install script](../architecture/overview.md#install-scripts) of the newest full release, so
there is one updater. Nothing else uses the network.

- **The version** comes from that release's `SHA256SUMS`. A copy that is as new or newer, such as a pre-release, is up to date.
- **Only the install script's own copies change**, which it knows by their mark. For Homebrew and winget, known by the
  real path of the program, the message gives their command, and otherwise the address of the releases.
- **`--check`** only says whether there is a newer version, for any copy. The exit code is 0 either way.
- **Downloads** use `curl`, or else GNU `wget`, under the scripts' own rules. On Windows, `curl.exe` and PowerShell are those
  that come with it. No program is taken from the current directory, and the script runs only if its checksum is right.
- **What cannot change or start an update** is in the [safety rules](../architecture/configuration.md#safety).

## Changelog

`CHANGELOG.md` says what changed for users and plugin authors, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

- Each release has a part of its own, which is at the top of its notes, above GitHub's list of pull requests since the
  last full release. A pre-release has the "Unreleased" part, and GitHub's list since the release before it.
- A release with no such part, or an empty one, stops before anything is built.
- Anything that breaks or needs action, such as in the config or plugin contract, says so first and what to do.
