# Releasing

## Context

Publishes a [release](../specs/operations/releases.md) from a commit on `trunk`. GitHub lets
only administrators add or delete version tags, and nobody change a published release, so try a pre-release first when the packaging has changed.

## Execution

1. In a pull request, set `version` in `Cargo.toml` to the new version, such as `1.2.0` or `1.2.0-rc.1`, and run
   `cargo update --workspace`. Unless it is a pre-release, also:
   - In `CHANGELOG.md`, turn "Unreleased" into that version with the date, put an empty "Unreleased" above it, and update
     the addresses at the end.
   - If the README's install commands still name a version, change their addresses to
     `https://github.com/jdc-projects/md-export/releases/latest/download/install.sh` and `install.ps1`, without the
     version. They fail until the release is published, so do not leave long between.
2. Merge it once its Release run has passed too, which is not a required check. Then tag it:

   ```bash
   git fetch origin
   version=$(git show origin/trunk:Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p')
   git tag "v$version" origin/trunk && git push origin "v$version"
   ```

The Release workflow does the rest, [publishing what the pull request tested](../specs/operations/releases.md#building-once). If it fails before publishing for a passing reason, re-run its failed jobs. If the
code is at fault, delete the tag in both places, or the next push sends the old commit again. Then fix it and start again. A fix that
keeps the version is tested on every platform only by the new tag, so raise the version if you want that before merging:

```bash
git push --delete origin "v$version"
git tag --delete "v$version"
```

## Validation

- The release has five archives, the JSON Schemas, `install.sh`, `install.ps1` and `SHA256SUMS`.
- An archive downloaded in a browser converts a document after following the README.
