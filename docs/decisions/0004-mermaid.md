# 0004: `merman` for Mermaid

**State:** decided

## Context

Mermaid must work in the self-contained binary. In a trial, Typst 0.15 drew Mermaid 13's own SVG with black boxes and missing lines, because it relies on CSS variables.

## Decision

`merman`, a Rust port. In the same trial it drew flowchart, sequence and class diagrams correctly. It is an exception to the well-supported-library rule: under a year old and almost entirely one author's work. It stays behind the plugin contract so it can be replaced.

## Options

| Option                              | Pros                                        | Cons                                                           |
| ----------------------------------- | ------------------------------------------- | -------------------------------------------------------------- |
| `merman`                            | Native; output made for Typst; active       | Young; one main author; may lag or differ from Mermaid         |
| Official Mermaid in QuickJS         | The real thing; Mermaid 13 needs no browser | About 1 s to load in a trial; SVG needs its CSS resolved first |
| Official Mermaid as external plugin | The real thing; simplest fallback           | Needs Node                                                     |
| `mermaid-rs-renderer`               | Native                                      | Fewer recent downloads than `merman`; not trialled             |
