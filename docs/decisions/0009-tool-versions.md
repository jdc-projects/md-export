# 0009: `mise` for tools and tasks

**State:** decided

## Context

The gates use many tools that Cargo does not manage. They must behave the same on macOS, Linux, Windows and CI.

## Decision

`mise` installs the pinned tools and runs the tasks. `rustup` still manages Rust, and `uv` Python packages.

## Options

| Option                     | Pros                                                            | Cons                                                          |
| -------------------------- | --------------------------------------------------------------- | ------------------------------------------------------------- |
| `mise`                     | One file for versions and tasks; checksums; all three platforms | One more tool to install; Dependabot does not update its file |
| Pinned containers          | Identical everywhere                                            | Linux containers cannot be relied on in macOS or Windows CI   |
| `just` and `cargo install` | Common in Rust projects                                         | Slow installs from source; covers only Rust tools             |
