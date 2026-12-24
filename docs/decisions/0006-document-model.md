# 0006: mdast as the document model

**State:** decided

## Context

The document tree is part of the plugin contract, so changing it breaks every plugin.

## Decision

[mdast](https://github.com/syntax-tree/mdast), serialised as JSON.

## Options

| Option       | Pros                                                              | Cons                                           |
| ------------ | ----------------------------------------------------------------- | ---------------------------------------------- |
| mdast        | Documented; language-neutral; JavaScript plugins can use `remark` | Markdown-shaped, so other inputs must fit it   |
| Pandoc's AST | Covers many formats; existing filters                             | Tied to Pandoc's versions                      |
| Our own      | Fits exactly                                                      | More to design and document; no existing tools |
| HTML         | Universal                                                         | Loses structure; Typst cannot take it directly |
