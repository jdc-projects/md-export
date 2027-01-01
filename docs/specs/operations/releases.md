# Releases

| Platform | Architectures |
| -------- | ------------- |
| macOS    | arm64         |
| Linux    | arm64, x86-64 |
| Windows  | arm64, x86-64 |

- Semantic versioning. The plugin contract and config carry versions of their own.
- **Merging a new version releases it.** When the version in `Cargo.toml` changes on `trunk`, the Release workflow publishes it and adds its tag. It
  refuses a version lower than the highest, or with a tag on another commit, and checks that again just before it publishes.
- A release has an archive for each platform on GitHub Releases, with checksums and
  build provenance, once each is [built and tested](#building-once). Each holds the [whole folder](../architecture/overview.md#installation), and every test runs against
  that folder once unpacked. A version such as `1.2.0-rc.1` is a pre-release.
- **Programs are built with fat LTO in one codegen unit**, which makes them about 15% smaller and up to 4% faster. The tests are too, as Cargo builds them with the same settings.
- **The docs for reading offline**, `docs.html`, are one page made of the [website](website.md)'s docs of the same commit. Each
  platform's build makes it with the md-export that it has just built, and any warning stops the release. All platforms must
  make the same bytes, and the release has that page as a file too. `md-export docs` opens it.
- **`performance.json`** and a table in its notes say [how fast it is](../testing/performance.md) and how much memory it takes, next to the release before. If that [got meaningfully worse](../testing/performance.md#what-got-worse), an issue is opened, and the release goes on.
- It also has the two [install scripts](../architecture/overview.md#install-scripts), covered by the same checksums and
  provenance. Each installs the release it came with, so the address of the latest release gives the latest version.
  Publishing needs them to have installed, updated and removed the archives on every system they support.
- **Homebrew:** a release, but not a pre-release, writes the formula in
  [`homebrew-tap`](https://github.com/jdc-projects/homebrew-tap), which has its own tests. It installs the same archives. The key
  for that can only write there, and only `trunk` can use it.
- **Scoop:** the same, with the manifest in [`scoop-bucket`](https://github.com/jdc-projects/scoop-bucket).
- **Linux packages:** a `.deb` and an `.rpm` for each architecture, made from the same archives, are files of the release. They put
  the folder in `/usr/lib/md-export`, with a link in `/usr/bin`. We sign the index that `apt` and `dnf` read, which has each
  package's checksum, with a key that only `trunk` can use.
  - `apt` reads that index from the latest release itself.
  - `dnf` needs folders, which a release cannot have. So the release holds its index as an archive, and the website serves
    what is in it. Until the website has been published again, `dnf` goes on installing the version before.
- **The container image**, `ghcr.io/jdc-projects/md-export-cli`, holds the files of the same Linux archives, the system libraries that they load, and certificates,
  with the licences of those and Debian's record of their versions, for scanners. There is no distribution under it, no shell, and no offline docs.
  - It has the tags `2.5.0`, `2.5`, `2` and `latest`. A pre-release only has its own version.
  - It starts as root, as another user could not write to a folder of the user's under Docker on Linux, or under Podman. It works as any other user too, with a read-only file system and without a network.
  - What it installs and trusts is in `/home`, for a volume. It refuses to trust `/work`, where any project can be.
  - Before a release, it must make every example exactly as the archive does, on both processors, hold nothing unexpected and have no serious hole that Debian has fixed.
- **Afterwards** the run checks that every way to install leads to the new version: the install scripts and `md-export upgrade`, `apt`,
  `dnf`, Homebrew, Scoop, the container image and the website. It compares what they serve with the release's checksums, and installs nothing, as the same files were
  installed before. It waits up to 20 minutes for them, and then fails and names what is wrong. That does not undo the release. Pre-releases change none of these.
- macOS archives need macOS 13 or later, as Bun does. 1.0.0 was the last version for Intel Macs, which the install script tells their users. Windows archives need nothing installed.
- Linux archives need glibc 2.28 or later, as in Debian 10, Ubuntu 20.04 and Red Hat Enterprise Linux 8. x86-64 archives hold the Bun that needs no recent processor.
- Each release includes the plugin JSON Schemas and third-party licences, including those of Mermaid, Bun and the
  embedded fonts.
- Download size is recorded per release. One over the limit in the release workflow blocks it, until a pull request
  raises the limit and says why.

## Upgrades

`md-export upgrade` installs the newest full release as the [install script](../architecture/overview.md#install-scripts)
would, but starts no program except md-export. Only this,
[installing what a config uses](../architecture/configuration.md#plugins-from-git) and [news of a newer version](#news-of-a-newer-version) use the network.

- **The version** comes from that release's `SHA256SUMS`. A copy that is as new or newer, such as a pre-release, is up to date.
- **Only the install script's own copies change**, which it knows by their mark. For Homebrew and Scoop, known by the
  real path of the program, and for `apt` and `dnf`, known by a file in their packages, as our container image is, the message says how, and otherwise the address of the releases.
- **`--check`** only says whether there is a newer version, for any copy. The exit code is 0 either way.
- **The old copy** downloads the new version's archive over HTTPS only, checks it, unpacks it inside the root and moves it to
  its place. **The new one** then switches to itself and deletes the others, as `md-export update --finish`, its name since before 2.0. So each version
  decides its own layout, and every later one must keep that hidden option.
- **If anything fails**, the old version stays in use, and the new one is removed. It shares the scripts' lock, so only one runs. Ctrl-C waits while files are put in place.
- **1.1.0** instead runs the newest release's install script, which must therefore go on updating.
- **What cannot change or start an upgrade** is in the [safety rules](../architecture/configuration.md#safety).

### News of a newer version

`convert`, `run` and md-export without a command say in one line at the end that there is a newer version, and how to get it. It is only information, so nothing fails because of it.

- **Only for people:** standard output and standard error are a terminal. Not with `--quiet` or `--log-format json`, if `CI` is set, or in our container image. `--watch` says it before it first waits.
- **It asks once a day**, for `SHA256SUMS` of the newest release as `upgrade` does, but follows no redirect: where GitHub leads has the version in it, so that is a single
  request. It sends what every request of md-export does, its own name and version, and no token.
- **A run asks while it works**, and at the end waits until a second after it asked. Most conversions are done sooner than the fifth of a second that GitHub takes, so without
  that they would never hear. It only asks once the config is read and there is a document to convert. A run that fails, or is stopped, does not wait. It still counts as the day's, as does one without a network.
- **The answer is kept** in `$XDG_CACHE_HOME/md-export/newest-version.json`, by default in `~/.cache`; on Windows, `%LOCALAPPDATA%\md-export\cache`. Runs for the rest of the day use that. If it cannot be written, nothing asks.
- **A package manager** gets a version after GitHub, so copies from one say it an hour after they first knew of it.
- **`MD_EXPORT_NO_UPGRADE_CHECK`** turns it off, and so does [`upgrade_check: false`](../architecture/configuration.md) in the config that applies, the user's or the computer's. If the user's or the computer's cannot be read, or has anything but `true` there, that counts as `false`. `config check` says if one of those turns it off for another config.

## GitHub action

`action.yml` makes this repository a GitHub action, which installs md-export and runs a config's jobs.

- **It is for Linux runners**, as hardly anybody makes documents on others. macOS and Windows are best effort: it has what they need, but nothing tests it there.
- **Its version is md-export's:** it installs the version in the `Cargo.toml` of the commit that it is used at. There is no moving tag such as `v2`,
  as version tags never move, and a new version should change nobody's documents unasked.
- **It installs into the runner's tool cache**, with a folder for each version and processor, after checking the archive's checksum. So it downloads
  a version once in a job, and once in all on a runner of one's own, where jobs side by side can use different versions. Each install has a folder of its own, and one file
  names the one to use, so jobs never change what another uses. md-export itself is not in `actions/cache`, as that would be a download too.
- **Plugins, designs and fonts** are in `actions/cache`, by what is in the lock file.
- **It never adds trust by itself**, and what a workflow gives holds for that step alone, not for the runner's user. It passes the config by `MD_EXPORT_CONFIG`, as `--config`
  would let one in the repository add plugins. It refuses a whole path, which would too.
- **Its user's own config is not used**, so a repository without a config is an error.
- **What a workflow gives it never becomes part of a script**, only of its environment. What md-export prints cannot be a command to GitHub.
- **It lasts for the job:** later steps have md-export on `PATH`, `SOURCE_DATE_EPOCH`, and warnings and errors on their lines, if they run at the top of the repository.

## Building once

A release publishes the archives that its pull request built and tested, rather than building the same code again.

- **The same code:** the released commit must be the merge of that pull request, whose last commit must have the same Git
  tree. The run must have passed, and started before the merge. All of this comes from GitHub's records. Only that it
  tested every platform comes from the run itself.
- **Never from a fork or an unmerged pull request.** But GitHub takes a run's workflow from the branch that the pull
  request is to be merged into, and does not record which that was. So anybody who can push to this repository could
  prepare a false run before the merge, with nothing of it to see in `trunk`: give that right only to those trusted to release.
- **Otherwise the run on `trunk` builds and tests everything itself**, such as when the archives have expired, after 90 days.
- **The provenance** still proves that this repository's Release workflow published an archive, and from which commit. The run
  it names published it, but may not have built it. The release's notes link to the one that did, for the 90 days that GitHub keeps it.

## Changelog

`CHANGELOG.md` says what changed for users and plugin authors, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

- Each release has a part of its own, which is at the top of its notes, above GitHub's list of pull requests since the
  last full release. A pre-release has the "Unreleased" part, and GitHub's list since the release before it.
- A release with no such part, or an empty one, stops before anything is built.
- Anything that breaks or needs action, such as in the config or plugin contract, says so first and what to do.
