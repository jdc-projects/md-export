# Guardrails

One command, `mise run check`, runs every gate locally, and CI runs the same tasks. Warnings fail.
An exception names the single finding it covers and says why.

| Concern                       | Tool                                                                           |
| ----------------------------- | ------------------------------------------------------------------------------ |
| Formatting                    | `rustfmt`; Prettier (Markdown, YAML, JSON); Ruff (Python)                      |
| Lint, complexity              | Clippy, with `pedantic` and its complexity limits; Ruff and Pyright            |
| Unsafe code                   | Forbidden in every crate                                                       |
| Dead code                     | Compiler lints, including `unreachable_pub`                                    |
| Unused dependencies           | `cargo-machete`                                                                |
| Duplication                   | `jscpd`                                                                        |
| Public API and schema changes | `cargo-semver-checks`; generated JSON Schemas compared with the committed ones |
| Spelling                      | `typos`                                                                        |
| Documentation                 | `lychee` for links; every Mermaid block renders; `rustdoc` warnings            |
| Workflows                     | `actionlint`, `zizmor`                                                         |
| Dependencies                  | `cargo-deny`: advisories, licences, sources, duplicate versions                |
| Code security                 | `opengrep`                                                                     |
| Secrets                       | `gitleaks`                                                                     |
| Mutation                      | `cargo-mutants`                                                                |

**If the project gains containers or infrastructure as code, their gates come with them in the same
change:** at least `hadolint` and `trivy` for images, and `checkov` with the tool's own validation for
infrastructure.

## Git hooks

`lefthook` runs them. Both limits are for a warm build.

| Hook       | Limit      | Runs                                                   |
| ---------- | ---------- | ------------------------------------------------------ |
| Pre-commit | 10 seconds | Formatting, spelling and secrets, on staged files only |
| Pre-push   | 1 minute   | Formatting, Clippy, unit tests, secrets                |

A hook that goes over its limit loses its slowest check to CI. Hooks are for quick feedback; CI
decides.

## Tool versions

`mise` installs every tool at an exact version with a checksum, the same on all platforms. The Rust
version is in `rust-toolchain.toml`.
