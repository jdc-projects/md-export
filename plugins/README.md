# Built-in plugins

The [architecture overview](../docs/specs/architecture/overview.md#components) says what is here and in each crate, and the
[plugin spec](../docs/specs/architecture/plugins.md) how plugins work.

`html/`, `pdf/` and `png/` have no code, only a manifest and a sample, because their programs are ordinary Rust crates:
[`crates/md-export-html/`](../crates/md-export-html), and [`crates/md-export-typst/`](../crates/md-export-typst) for the
other two. `mermaid/` and `charts/` have a script for Mermaid and Vega-Lite, and measure text with a small Rust add-on,
[`crates/md-export-text-addon/`](../crates/md-export-text-addon). `callouts/`, `contents/`,
`includes/` and `tables/` are scripts alone, `emoji/` and `qr/` have a small package each, and `maths/` is one with MathJax.
`docx/` has scripts that write Word files, after `md-export-typst` has done what the PDF needs too,
and `shared/` is not a plugin, but holds what several of them use. The add-on for text and `md-export-typst` end up there too.

The scripts are [TypeScript](../docs/specs/testing/guardrails.md#typescript). Each becomes one `plugin.js`, with its libraries and
[bytecode](../docs/specs/architecture/plugins.md#starting-it). Bytecode allows no `await` outside a function.

None runs from here. `mise run dist` makes those, and puts them, the built programs and the manifests together in
`target/dist/plugins/`, which is what `target/dist/md-export` uses.
