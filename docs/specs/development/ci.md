# Continuous integration

GitHub Actions on GitHub's standard hosted runners only, which are free for public repositories.
Larger runners are not.

```mermaid
flowchart LR
  pr([Pull request]) --> gates[Gates: Linux]
  pr --> tests[Build and black-box tests: Linux, macOS, Windows]
  pr --> mutation[Mutation, changed lines: Linux]
  gates --> required[Required check]
  tests --> required
  mutation --> required
  required --> trunk([trunk]) --> cache[Warm the caches]
  tag([Version tag]) --> release[Build and test every released platform] --> publish[Publish]
```

- **Each platform builds and tests on its own runner.** Cross-compiling could build most binaries from Linux,
  but fonts, paths, processes and plugins must be tested on the real system.
- **One required check** passes only when every job has succeeded, so adding a job needs no change to
  the branch rules.
- **Branches must be up to date with `trunk` to merge.** What was tested is then what lands, so
  `trunk` does not repeat the tests. It only saves the caches that pull requests restore.
- **A pull request finishes within 15 minutes.** Going over is a bug.
- **Failures leave evidence:** the PDFs, page images and visual differences are kept as artefacts.

## Security

- Actions are pinned by commit SHA. Workflow tokens are read-only unless a job needs more.
- Pull requests need no secrets. `pull_request_target` is not used.
- Only the release job can publish, and only from a version tag.

## Dependency updates

- Dependabot opens weekly pull requests a week after a release, grouped by ecosystem, with majors
  separate. Security updates come at once. None merges itself.
- A weekly workflow fails when a tool Dependabot cannot update has fallen behind.
- An accepted advisory names why it is safe and expires within 30 days.
