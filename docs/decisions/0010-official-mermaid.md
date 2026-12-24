# 0010: Official Mermaid, in QuickJS

**State:** decided

## Context

Supersedes [0004](0004-mermaid.md), which chose `merman` before its cost was agreed: a young library, almost entirely one author's work. Two things then changed. Mermaid 13's `output.cssVariables: false` setting removes the CSS that Typst could not draw, and QuickJS compiled into Rust proved small and fast.

In a trial on macOS, a 4 MB Rust program holding QuickJS and Mermaid loaded in about 0.2 s and produced an SVG for all 543 examples in about 1 s. The examples were those in Mermaid's documentation. Some used simpler layouts or lacked icons, because Mermaid publishes ELK, grid layout and icon packs separately. Typst drew 542, and refused one that loads a remote image. Its drawings matched Chrome's of the same SVGs to about 1%, except one with emoji, which depends on fonts rather than on Mermaid. Non-Latin scripts, Linux and Windows were not tried.

## Decision

Run Mermaid's own published bundle in QuickJS, through `rquickjs`. Plugins that need a full JavaScript runtime bring their own.

## Options

| Option                   | Pros                                                       | Cons                                                                                               |
| ------------------------ | ---------------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| Mermaid in QuickJS       | The real thing; every built-in diagram type; single binary | 0.2 s to load; no Node or browser features; ELK, grid layout and icon packs are extra              |
| `merman`                 | Pure Rust                                                  | Young; one main author; may lag or differ from Mermaid                                             |
| Mermaid in a bundled Bun | The real thing; runs nearly any JavaScript                 | Adds about 140 to 165 MB; unpacked at run time; LGPL parts; its security fixes become our releases |
| Mermaid as a Node plugin | The real thing                                             | Mermaid would not work without Node                                                                |
