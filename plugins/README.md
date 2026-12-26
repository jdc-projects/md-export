# Built-in plugins

The [architecture overview](../docs/specs/architecture/overview.md#components) says what is here and in each crate, and the
[plugin spec](../docs/specs/architecture/plugins.md) how plugins work.

`pdf/` has no code, only a manifest and a sample, because its program is an ordinary Rust crate:
[`crates/md-export-pdf/`](../crates/md-export-pdf). Mermaid's JavaScript is here, with a small Rust add-on for text in
[`mermaid/native/`](mermaid/native). These two share [`crates/md-export-text/`](../crates/md-export-text). `callouts/`,
`includes/` and `tables/` are scripts alone, and `maths/` is one with MathJax. `charts/` has a script for Vega-Lite,
and `shared/` is not a plugin, but holds what several of them use. The add-on for text ends up there too.

None runs from here. `mise run dist` puts the built programs, manifests and Mermaid's own bundle together in
`target/dist/plugins/`, which is what `target/dist/md-export` uses.
