# 0008: Black-box tests in pytest

**State:** decided

## Context

Tests should check the CLI, config, plugin contract and PDFs without depending on the language the tool is written in. They must run on macOS, Linux and Windows.

## Decision

Test cases as data, run by pytest (through `uv`) against the built binary. Rust unit tests only for dense logic.

## Options

| Option               | Pros                                                                                                    | Cons                                                         |
| -------------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| pytest               | Independent of Rust; `pypdf` and `pypdfium2` install on every platform; Python plugins tested naturally | A second toolchain for contributors                          |
| Rust with `trycmd`   | One toolchain; cases are data                                                                           | Harness tied to Rust; more work to inspect PDFs              |
| Vitest or Playwright | Familiar from other projects                                                                            | A second toolchain; built around browsers or JavaScript code |
