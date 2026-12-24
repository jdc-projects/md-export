# 0008: Black-box tests in a separate Rust crate

**State:** decided

## Context

Most tests should check the CLI, config, plugin contract and PDFs from outside, without touching the code. They must run on macOS, Linux and Windows.

## Decision

Test cases as data, run by a Rust crate that depends on no other crate in the workspace, so it can only use the built binary. In a trial, Rust libraries read the pages, bookmarks, language and tags of sample PDFs and drew their pages. Unit and integration tests in the other crates remain welcome.

## Options

| Option              | Pros                                                         | Cons                                                                                                  |
| ------------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------- |
| Separate Rust crate | One toolchain; `cargo test` runs everything; cases stay data | Text extraction misplaces spaces; `hayro` is by the author of Typst's PDF writer, so less independent |
| pytest              | Mature PDF libraries; independent of the tool's language     | A second toolchain, with its own linters, for every contributor and CI job                            |
| `trycmd` alone      | Ready-made CLI cases                                         | Compares text output only, not PDFs                                                                   |
