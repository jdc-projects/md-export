# 0019: Our own font subsets for HTML

**State:** decided

## Context

A web page that holds a font from Google Fonts should hold only the characters it uses: a whole font is 100 KB to 10 MB for each
style. The letters must still join, stack and have the right space between them, in any script.

## Decision

`md-export-html` cuts fonts down itself, with `read-fonts` to read them and find the glyphs that ligatures and joining can lead
to, and `ttf2woff2` to compress the result.

- **Glyphs keep their numbers.** Unused ones become empty, and the tables for ligatures, joining and spacing are copied as they
  are. Nothing that is hard to get right is rewritten.
- **The copy has another name**, as the licence of some fonts keeps theirs for unchanged ones. The notices of copyright and licence stay.
- **A font that this cannot handle goes in whole:** one with coloured glyphs, or whose licence is not the OFL or Apache's.

A page has 8 to 60 KB for each style. In a trial with 134 families and text in 15 scripts, the pages looked the same as with
whole fonts in Chromium, Firefox and WebKit.

## Options

| Option                     | Pros                                      | Cons                                                                       |
| -------------------------- | ----------------------------------------- | -------------------------------------------------------------------------- |
| Our own, with `read-fonts` | Small and simple; already in our build    | Files twice as large as the smallest                                       |
| `fontcull`                 | Smallest files, 9 to 20 KB for each style | A year old; brings copies of older libraries; failed on Noto Nastaliq Urdu |
| `subsetter`, as Typst uses | In our build already                      | For PDFs: drops what browsers need for ligatures, joining and spacing      |
| HarfBuzz's own             | The most used                             | C++, which every platform would have to build                              |
| Whole fonts                | Nothing to go wrong                       | Megabytes for each page                                                    |
