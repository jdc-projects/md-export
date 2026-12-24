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
the pinned Rust the first time `cargo` runs. The build embeds Mermaid from the npm packages: `mise` tasks fetch
them when needed, but plain `cargo` does not, so run `mise run packages` after they change.

| Command               | Does                                                                           |
| --------------------- | ------------------------------------------------------------------------------ |
| `mise run check`      | Runs every gate; do this before opening a pull request                         |
| `mise run test`       | Builds the binary and runs every test                                          |
| `mise run test-linux` | Runs every test on Linux, in a container                                       |
| `mise run approve`    | Accepts [changed pages](../../crates/md-export-tests/README.md#approved-pages) |
| `mise run fix`        | Formats everything                                                             |
| `mise tasks`          | Lists the rest                                                                 |

`test-linux` is optional and needs [Podman](https://podman.io) with its machine running. It tests this computer's
processor type, so on an Apple silicon Mac that is ARM Linux, which CI does not cover. Its build cache is in two
volumes; to free the space, run `podman volume rm md-export-target md-export-cargo`.

To update a tool, change `mise.toml`, then run `mise lock`.

## Validation

`mise run check` passes.
