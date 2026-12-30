# Built-in plugins

The [architecture overview](../docs/specs/architecture/overview.md#components) says what is here and in each crate, and the
[plugin spec](../docs/specs/architecture/plugins.md) how plugins work.

`html/`, `pdf/` and `png/` have no code, only a manifest and a sample, because their programs are ordinary Rust crates:
[`crates/md-export-html/`](../crates/md-export-html), and [`crates/md-export-typst/`](../crates/md-export-typst) for the
other two. Mermaid's script is here, with a small Rust add-on for text in
[`mermaid/native/`](mermaid/native). It shares [`crates/md-export-text/`](../crates/md-export-text) with `md-export-typst`. `callouts/`, `contents/`,
`includes/` and `tables/` are scripts alone, `emoji/` and `qr/` have a small package each, and `maths/` is one with MathJax. `charts/` has a script for Vega-Lite,
`docx/` has scripts that write Word files, after `md-export-typst` has done what the PDF needs too,
and `shared/` is not a plugin, but holds what several of them use. The add-on for text and `md-export-typst` end up there too.

The scripts are [TypeScript](../docs/specs/testing/guardrails.md#typescript), which Bun runs as it is.

None runs from here. `mise run dist` puts the built programs, manifests, scripts and the libraries they need together in
`target/dist/plugins/`, which is what `target/dist/md-export` uses.
