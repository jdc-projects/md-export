# Continuous integration

GitHub Actions on GitHub's standard hosted runners only, which are free for public repositories.
Larger runners are not.

```mermaid
flowchart LR
  pr([Pull request]) --> gates[Static gates: Linux]
  pr -- changes more than documentation --> tests[Build and all tests: Linux, macOS, Windows]
  pr -- changes more than documentation --> mutation[Mutation, changed lines: Linux]
  pr -- changes a plugin in TypeScript --> plugins[Mutation of plugins, changed lines: Linux] --> summary[Summary of the run]
  pr -- "changes only documentation, and the website's docs" --> website[Build and the website's tests: Linux]
  pr --> codeql[CodeQL: Linux] --> alerts[Code scanning rule] --> trunk
  gates --> required[Required check]
  tests --> required
  mutation --> required
  website --> required
  required[Required check] --> trunk([trunk]) --> cache[Warm the caches, run CodeQL]
  trunk -- changes the website --> site[Publish the website]
  pr -- changes the version --> release
  pr -- changes the packaging --> few[Build, test and install on Linux x86-64 only]
  trunk -- new version, and its pull request tested the same code --> publish
  trunk -- new version otherwise --> release[Build, test and install on every released platform] --> install[Install the complete release on Linux] --> publish[Sign the Linux index and publish] --> packages[Update the Homebrew tap, Scoop bucket and website]
```

- **Each platform builds and tests on its own runner.** Cross-compiling could build most binaries from Linux,
  but fonts, paths, processes and plugins must be tested on the real system.
- **One required check** always runs, and fails if any job failed, was cancelled or was skipped, except for tests that the change does not need. Adding
  a job needs no change to the branch rules. Only the mutation tests of plugins are not part of it, as not every gap there needs a test.
- **Branches must be up to date with `trunk` to merge.** What was tested is then what lands, so
  `trunk` does not repeat the tests. It only saves the caches that pull requests restore, and runs
  CodeQL to keep its alerts current.
- **The Release workflow needs a macOS or Windows runner once** for each platform, to build an archive, test it and install it, as
  macOS runners are scarce.
- **CI and the release start the tests with the same task and shell**, `mise run test-built`, so that what passes in a pull request passes in its release. The release gives it
  the packed archive and an optimised build. A step that only one of them has says why.
- **The complete release is installed in several jobs side by side**, as each kind of Linux takes a minute or more. All must pass before
  anything is signed or published. More jobs would gain little, as each downloads the whole release.
- **Every platform is tested where it counts: in the pull request that releases**, whose archives are then
  [the ones published](../operations/releases.md#building-once). Others that change the packaging try only Linux x86-64, unless
  they have the label `all platforms`, for a change that concerns another. The label does nothing in one that leaves the packaging alone. The file `.github/release-platforms.yml` lists them.
- **Documentation alone runs no tests** in a pull request to `trunk`, only the static gates, which check it, and CodeQL, whose results the branch rules
  need. `scripts/code-changed.sh` has the list of what counts, and anything not on it is tested. The
  [website](../operations/website.md) counts, except for its docs of `trunk`.
- **The website's docs of `trunk`, and the examples, need only [their own tests](../testing/strategy.md#website)**, on Linux. The page on installing is an
  exception that runs everything, as the install script's tests use its commands on each system. Its commands for `apt` and `dnf` are
  tried when the packaging changes and in every release's pull request, before they are in the docs of a release.
- **Few jobs in ordinary pull requests.** A new platform or kind of system goes into the release's pull request only. A job in every
  pull request needs a reason: that it often finds what nothing else there does.
- **The [GitHub action](../operations/releases.md#github-action) is tried on Linux, and only if its own files change**, with the md-export released last. Nothing is built for it.
- **A pull request finishes within 15 minutes** once the caches are warm. Going over is a bug, except when it also builds the release archives.
  The mutation tests of plugins, for which nobody has to wait, stop after 30 minutes and say so.
- **Failures leave evidence:** the PDFs, page images and visual differences are kept as artefacts.

## Security

- Actions are pinned by commit SHA. Workflow tokens are read-only unless a job needs more.
- Pull requests need no secrets. `pull_request_target` is not used.
- CodeQL alerts block merging through a code scanning rule in the branch rules, since its job passes
  even when it finds something.
- Only the release job can publish a release, and it does so for a new version in `trunk`. Only `trunk` can publish the website, and only
  its runs can use the keys to the Homebrew tap and Scoop bucket, and each key can write to that one repository. The same goes for the key that signs the index of the Linux packages.
- Anybody with write access could still publish a release by hand, without those keys or any tests, as GitHub cannot limit new tags to a workflow's own
  token. Give that access only to those trusted to release. Only administrators can move or delete a version tag.

## Dependency updates

- Dependabot opens weekly pull requests a week after a release, grouped by ecosystem, with majors
  separate. Security updates come at once. None merges itself.
- A package that must have the version that another uses, such as Typst, is updated with that one. Dependabot leaves it alone but for security updates, by
  a list in `.github/dependabot.yml`. If the other brings a newer version, `cargo-deny` finds two and fails.
- Dependabot cannot update the tools `mise` manages. A weekly workflow opens an issue when one has been
  behind for more than a week.
- An accepted advisory names why it is safe and expires within 30 days, which `cargo-deny` enforces.
