# Guardrails

One command, `mise run check`, runs every gate locally except CodeQL and mutation, and CI runs the same tasks. Warnings fail.
An exception names the single finding it covers and says why.

| Concern                 | Tool                                                                                                                               |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Tests                   | Every suite in the [strategy](strategy.md)                                                                                         |
| Formatting              | `rustfmt`; Prettier (Markdown, YAML, JSON)                                                                                         |
| Lint, complexity        | Clippy, with `pedantic`, `too_many_lines` and `excessive_nesting` (limits in `clippy.toml`)                                        |
| Install scripts         | `shellcheck`; `PSScriptAnalyzer`, in CI only                                                                                       |
| Unsafe code             | Forbidden in every crate but the Mermaid plugin's add-on, whose bindings generate it                                               |
| Dead code               | Compiler lints, including `unreachable_pub`                                                                                        |
| Unused dependencies     | `cargo-machete`                                                                                                                    |
| Duplication             | `jscpd`                                                                                                                            |
| Plugin contract changes | Generated JSON Schemas compared with the committed ones                                                                            |
| Spelling                | `typos`                                                                                                                            |
| Documentation           | `lychee` for links within the repository; every Mermaid block renders; `rustdoc` warnings; the website builds, with no broken link |
| Workflows               | `actionlint`, `zizmor`                                                                                                             |
| Dependencies            | `cargo-deny`: advisories, licences, sources, duplicate versions                                                                    |
| Code security           | CodeQL, in CI only                                                                                                                 |
| Secrets                 | `gitleaks`; GitHub push protection                                                                                                 |
| Mutation                | `cargo-mutants`, in CI only                                                                                                        |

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

`mise` installs every tool at an exact version, with a checksum, except Prettier, Mermaid and what the website needs, which come
from npm. CI installs from the lockfiles only. The Rust version is in `rust-toolchain.toml`.
