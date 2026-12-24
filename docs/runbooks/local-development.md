# Local development

## Context

First-time setup of a machine. Rust is managed by [`rustup`](https://rustup.rs), which also needs a C
linker: Xcode Command Line Tools on macOS, `build-essential` or equivalent on Linux, Visual Studio
Build Tools on Windows.

## Execution

Install `rustup` from [rustup.rs](https://rustup.rs), open a new terminal, then:

```bash
rustup update stable
rustup default stable
```

## Validation

`cargo --version` and `cargo clippy --version` each print a version.
