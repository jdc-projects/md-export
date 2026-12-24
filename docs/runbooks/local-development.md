# Local development

## Context

First-time setup of a machine. Tools are managed by [`mise`](https://mise.jdx.dev), and Rust by [`rustup`](https://rustup.rs), which also needs a C
linker: Xcode Command Line Tools on macOS, `build-essential` or equivalent on Linux, Visual Studio
Build Tools on Windows.

## Execution

Install `rustup` from [rustup.rs](https://rustup.rs) and `mise` by its
[installation guide](https://mise.jdx.dev/installing-mise.html), open a new terminal, then:

```bash
rustup update stable
rustup default stable
```

## Validation

`cargo --version`, `cargo clippy --version` and `mise --version` each print a version.
