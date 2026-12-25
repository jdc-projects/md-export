# Releasing

## Context

Publishes a [release](../specs/operations/releases.md) from a commit on `trunk`. GitHub lets
only administrators add or delete version tags, and nobody change a published release, so try a pre-release first when the packaging has changed.

## Execution

1. In a pull request, set `version` in `Cargo.toml` to the new version, such as `1.2.0` or `1.2.0-rc.1`, and run
   `cargo update --workspace`.
2. Once it is merged, tag it:

   ```bash
   git fetch origin
   version=$(git show origin/trunk:Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p')
   git tag "v$version" origin/trunk && git push origin "v$version"
   ```

The Release workflow does the rest. If it fails before publishing for a passing reason, re-run its failed jobs. If the
code is at fault, delete the tag in both places, or the next push sends the old commit again. Then fix it and start again:

```bash
git push --delete origin "v$version"
git tag --delete "v$version"
```

## Validation

- The release has five archives, the JSON Schemas and `SHA256SUMS`.
- An archive downloaded in a browser converts a document after following the README.
