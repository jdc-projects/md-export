# Guardrails

One command, `mise run check`, runs every gate locally except CodeQL and mutation, and CI runs the same tasks. Warnings fail.
An exception names the single finding it covers and says why.

| Concern                 | Tool                                                                                                                               |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Tests                   | Every suite in the [strategy](strategy.md)                                                                                         |
| Formatting              | `rustfmt`; Prettier (Markdown, YAML, JSON, TypeScript)                                                                             |
| Lint, complexity        | Clippy, with `pedantic`, `too_many_lines` and `excessive_nesting` (limits in `.cargo/clippy.toml`)                                 |
| Types in TypeScript     | `tsc`, with `strict`; `oxlint` for the ways around it and likely mistakes, [below](#typescript)                                    |
| Shell scripts           | `shellcheck`; `PSScriptAnalyzer` for `install.ps1`, in CI only                                                                     |
| Unsafe code             | Forbidden in every crate but `md-export-text-addon`, whose bindings generate it                                                    |
| Dead code               | Compiler lints, including `unreachable_pub`                                                                                        |
| Unused dependencies     | `cargo-machete`                                                                                                                    |
| Duplication             | `jscpd`                                                                                                                            |
| Plugin contract changes | Generated JSON Schemas, and the TypeScript types made from them, compared with the committed ones                                  |
| Spelling                | `typos`                                                                                                                            |
| Names of files          | `git ls-files` and a pattern: none that Windows cannot have                                                                        |
| Documentation           | `lychee` for links within the repository; every Mermaid block renders; `rustdoc` warnings; the website builds, with no broken link |
| Container image         | `hadolint` and `trivy`; the release also has `trivy` look for known holes in the system libraries                                  |
| Workflows               | `actionlint`, `zizmor`                                                                                                             |
| Dependencies            | `cargo-deny`: advisories, licences, sources, duplicate versions                                                                    |
| Code security           | CodeQL, in CI only                                                                                                                 |
| Secrets                 | `gitleaks`; GitHub push protection                                                                                                 |
| Mutation                | `cargo-mutants`, in CI only, and StrykerJS for the plugins in TypeScript: see the [strategy](strategy.md#mutation-tests)           |

**If the project gains containers or infrastructure as code, their gates come with them in the same
change:** at least `hadolint` and `trivy` for images, and `checkov` with the tool's own validation for
infrastructure.

## TypeScript

Our plugins, scripts and website are TypeScript that Bun, Node or Docusaurus runs or bundles. They remove the types without checking
them, so `mise run types` does:

- **`tsc`** checks every folder that `tsconfig.json` includes, and the website by its own `tsconfig.json`, as it runs in a browser too.
- **`oxlint`** forbids what `tsc` lets through: `any`, written or from a library, `!`, assertions that
  narrow a type, and comments that silence `tsc`. It also finds likely mistakes, such as a promise that nobody waits for: its category
  `correctness`, and single rules from others. None is about style. An exception names its rule and says why, right after it and `--`, or the task fails.
- **Tests have two of these rules less**, as the matchers of `bun:test` are `any`. In a `*.test.ts`, an `any` may be assigned to a
  variable of any type or passed to a function, so what `JSON.parse` gives is taken to be what the test says it is. A wrong one fails when the test runs.
- **A misspelt optional field** is only an error in an object written where its type is declared. `tsc` does not notice one next to
  a spread, in a variable without a type, or in what a callback without a return type gives. So the parts of an answer are whole objects with a
  declared type, and `withFields` changes a node. Nothing enforces this, so look for it in review.
- **Settings for MathJax and Mermaid** are not checked for names: MathJax has no types, and Mermaid's hold what the user gives.
- **Types end where the program starts.** What comes from outside, such as options and data files, is still checked as it runs.

Some stays JavaScript: the plugins of the test suites, as users may write theirs in it, the examples in the docs, and the docs of
released versions.

## Git hooks

`lefthook` runs them. Both limits are for a warm build.

| Hook       | Limit      | Runs                                                   |
| ---------- | ---------- | ------------------------------------------------------ |
| Pre-commit | 10 seconds | Formatting, spelling and secrets, on staged files only |
| Pre-push   | 1 minute   | Formatting, Clippy, types, unit tests, secrets         |

A hook that goes over its limit loses its slowest check to CI. Hooks are for quick feedback; CI
decides.

## Tool versions

`mise` installs every tool at an exact version, with a checksum, except Prettier, `tsc`, `oxlint`, the libraries of our plugins and what the website needs,
which come from npm. CI installs from the lockfiles only. The Rust version is in `rust-toolchain.toml`.
