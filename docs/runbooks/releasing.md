# Releasing

## Context

Publishes a [release](../specs/operations/releases.md) by merging a pull request that changes the version. Nobody can change a published
release, so try a pre-release first when the packaging has changed.

## Execution

1. In a pull request, set `version` in `Cargo.toml` to the new version, such as `1.2.0` or `1.2.0-rc.1`, and run
   `cargo update --workspace`. Unless it is a pre-release, also:
   - In `CHANGELOG.md`, turn "Unreleased" into that version with the date, put an empty "Unreleased" above it, and update
     the addresses at the end.
   - For a new minor or major version, name it in the addresses and workflows in `website/docs`, then run `mise run website-version 1.2`, which gives it its own docs on the
     [website](../specs/operations/website.md). They become the default as soon as this is merged, shortly before the release is out. For a patch, name it in the addresses and workflows in `website/docs` and in its minor version's copy, and bring what changed into that copy.
   - For a new major version, the one before is no longer supported: say so in `SECURITY.md`, and
     [move its docs](../specs/operations/website.md) off the website.
2. Merge it once its Release run has passed too, which is not a required check. **This publishes it.** Merge nothing else until it is out: once another merge has
   changed a workflow, GitHub does not let this one add its tag.

The Release workflow does the rest on `trunk`, [publishing what the pull request tested](../specs/operations/releases.md#building-once) and adding the tag. If it fails before
publishing for a passing reason, re-run its failed jobs. If the code is at fault, fix it in a pull request that also raises the version, as only a new
version is published.

If a workflow did change meanwhile, an administrator adds the tag, on the commit of that run, and then re-runs its failed jobs:

```bash
git fetch origin
git tag "v<version>" <commit> && git push origin "v<version>"
```

After a new major version is out, and not before, put this at the top of the notes of each release of the one before, which GitHub allows for
immutable releases too. For 1.x:

```bash
for tag in $(gh release list --limit 100 --json tagName --jq '.[].tagName | select(startswith("v1."))'); do
  notes=$(gh release view "$tag" --json body --jq .body)
  case $notes in "> [!WARNING]"*) continue ;; esac
  printf '> [!WARNING]\n> **Not supported.** [Install the latest version](https://md-export.jdc-projects.dev/install/) instead.\n\n%s\n' "$notes" |
    gh release edit "$tag" --notes-file -
done
```

After the first release with the container image, somebody who administers the organisation makes it public, as GitHub keeps a new package private: in the
[package's settings](https://github.com/orgs/jdc-projects/packages/container/md-export-cli/settings), "Change visibility". Then re-run the release's last job.

## Validation

- The release has five archives, four Linux packages with `InRelease`, `Packages` and the index for `dnf`, the JSON Schemas, the docs as one page, `install.sh`, `install.ps1` and `SHA256SUMS`.
- An archive downloaded in a browser converts a document after following the website.
- The Release run has passed. Its last job checks that every way to install leads to the new version, so there is no need to install it by hand. If that job
  fails, it names what is wrong: put that right, such as by running the Website workflow, then re-run the job.
