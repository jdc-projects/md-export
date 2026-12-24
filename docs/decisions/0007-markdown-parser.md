# 0007: Markdown parser

**State:** open

## Context

The parser must cover CommonMark, GFM and front matter, give line numbers, and produce [mdast](0006-document-model.md). To be settled by trying both on real documents.

## Options

| Option     | Pros                                       | Cons                                                 |
| ---------- | ------------------------------------------ | ---------------------------------------------------- |
| `markdown` | Produces mdast directly, with JSON support | Repository last updated April 2025                   |
| `comrak`   | Actively maintained                        | Needs a conversion to mdast, which we would maintain |
