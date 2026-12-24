# 0011: `comrak` as the Markdown parser

**State:** decided

## Context

Settles [0007](0007-markdown-parser.md). Both parsers read 143 real documents (mostly `trombone-synth`, Mermaid's documentation and this repository), a few maths and edge cases, and 12 hostile inputs of 50,000 or so repeated characters. Their trees were compared with those of `remark`, the JavaScript parser mdast comes from, and disputed cases with GitHub's own rendering.

## Decision

`comrak`, with about 100 lines converting its tree to mdast. Where it differs from `remark` it nearly always matches GitHub, which is what people write for. The one exception found is an empty `- [ ]` item, which it treats as a task.

## Options

| Option     | Pros                                                                                                                                                     | Cons                                                                                                                                                                                               |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `comrak`   | Actively maintained; every hostile input in under 0.25 s; about twice as fast; matches GitHub on maths, so "$5 and $10" stays text; can be stopped early | We maintain the conversion; table cell columns differ slightly from `remark`'s, though lines agree                                                                                                 |
| `markdown` | Same tree as `remark` for all 143 documents; no conversion                                                                                               | No commit since April 2025, with over 100 open issues and pull requests, some for crashes; three hostile inputs ran past 20 s and one took 18 s; reads "$5 and $10" as a formula, as `remark` does |
