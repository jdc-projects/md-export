# 0002: Rust

**State:** decided

## Context

A single self-contained binary and good performance are wanted, but Mermaid and much Markdown tooling is JavaScript.

## Decision

Rust. Typst and `merman` cover PDF and Mermaid natively, and [external plugins](0005-plugin-model.md) keep other languages available.

## Options

| Option                 | Pros                                         | Cons                                                                 |
| ---------------------- | -------------------------------------------- | -------------------------------------------------------------------- |
| Rust                   | Single binary; fast; Typst is a Rust library | Mermaid depends on a young port                                      |
| TypeScript on Node     | Official Mermaid; `unified` ecosystem        | Good PDF output needs Chrome; no single binary                       |
| TypeScript on Bun      | As Node, compiled to one file                | 136 MB with Mermaid alone; PDF still needs Chrome or a Typst binding |
| Rust with embedded Bun | Official Mermaid                             | Adds the same 136 MB, unpacked at run time                           |
| Python                 | WeasyPrint makes PDFs without a browser      | Mermaid needs a second runtime or a port                             |
| Pandoc with a wrapper  | Many formats already                         | Needs a PDF engine and Mermaid filter; its design rather than ours   |
