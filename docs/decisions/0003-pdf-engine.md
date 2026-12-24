# 0003: Typst for PDF

**State:** decided

## Context

The binary should make PDFs without other software installed.

## Decision

Typst, as a library. Styling uses its templates, not CSS. A Chrome-based renderer can be an external plugin if CSS or raw HTML is needed.

## Options

| Option            | Pros                                                      | Cons                                           |
| ----------------- | --------------------------------------------------------- | ---------------------------------------------- |
| Typst             | Embeds in the binary; typesetting quality; active         | No CSS or HTML; pre-1.0, so upgrades may break |
| Chrome            | CSS and HTML; trial gave page numbers, bookmarks and tags | Large separate install                         |
| WeasyPrint        | CSS without a browser                                     | Needs Python                                   |
| `krilla` directly | Full control in Rust                                      | We would write the layout engine               |
