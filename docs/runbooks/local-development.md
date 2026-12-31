# Local development

## Context

First-time setup of a machine. Tools are managed by [`mise`](https://mise.jdx.dev), and Rust by [`rustup`](https://rustup.rs), which also needs a C
linker: Xcode Command Line Tools on macOS, `build-essential` or equivalent on Linux, Visual Studio
Build Tools on Windows.

## Execution

Install `rustup` from [rustup.rs](https://rustup.rs) and `mise` by its
[installation guide](https://mise.jdx.dev/installing-mise.html), open a new terminal, then:

```bash
mise trust
mise install
mise run setup
```

This installs the pinned tools and the [Git hooks](../specs/testing/guardrails.md#git-hooks). `rustup` installs
the pinned Rust the first time `cargo` runs.

To try a change, run `mise run dist`, then `target/dist/md-export`. `cargo run` does not work, as md-export needs its
[plugins and Bun beside it](../specs/architecture/overview.md#installation).

| Command                  | Does                                                                                                                                            |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `mise run check`         | Runs every gate; do this before opening a pull request                                                                                          |
| `mise run dist`          | Builds md-export and its plugins in `target/dist`, laid out as a release                                                                        |
| `mise run test`          | Does the same, then runs every test                                                                                                             |
| `mise run test-linux`    | Runs every test on Linux, in a container                                                                                                        |
| `mise run test-looks`    | Looks at pages in a real browser, and at Word files in LibreOffice, and checks PDFs and Word files by the rules of their formats, in containers |
| `mise run docs`          | Converts our own docs to `target/docs`, with the md-export in `target/dist`                                                                     |
| `mise run test-install`  | Tests the install scripts and upgrading what `dist` made, or in the container image that `MD_EXPORT_IMAGE` names if it is set                   |
| `mise run approve`       | Accepts new JSON Schemas, the types made from them, and [changed pages](../../crates/md-export-tests/README.md#approved-pages)                  |
| `mise run website-start` | Shows the [website](../../website/README.md) as you edit it                                                                                     |
| `mise run fix`           | Formats everything                                                                                                                              |
| `mise tasks`             | Lists the rest                                                                                                                                  |

`test-looks`, `approve` and `test-random` need [Podman](https://podman.io) with its machine running, or Docker. `test-linux` is optional and needs Podman. It tests this computer's
processor type, so on an Apple silicon Mac that is ARM Linux, which CI covers only in the pull request of a release, or one with the label `all platforms`. Its build cache and tools
are in two volumes; to free the space, run `podman volume rm md-export-target md-export-cargo`.

On Windows, `test-install` changes your own `PATH` in the registry and puts it back at the end, so it runs only if you
set `CI` to `1`. Remove md-export first if you installed it.

To update a tool, change `mise.toml`, or `.bun-version` for Bun, then run `mise lock`.

## Validation

`mise run check` passes.
