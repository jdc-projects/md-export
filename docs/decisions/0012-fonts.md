# 0012: Embedded fonts

**State:** decided

## Context

Text, code, diagrams and emoji must look the same everywhere without installed fonts, and never show placeholder boxes. All the candidates may be embedded and redistributed.

## Decision

| Use      | Font                                   | Licence        | Size   |
| -------- | -------------------------------------- | -------------- | ------ |
| Text     | Libertinus Serif, four styles          | OFL-1.1        | 1.2 MB |
| Code     | DejaVu Sans Mono, four styles          | Bitstream Vera | 1.2 MB |
| Diagrams | Arimo, four styles                     | OFL-1.1        | 1.3 MB |
| Emoji    | Noto Color Emoji, without its SVG copy | OFL-1.1        | 5.0 MB |

Libertinus Serif and DejaVu Sans Mono are Typst's own defaults. Arimo is the first font Mermaid asks for. Other scripts, such as Chinese or Arabic, use system fonts, as embedding them would add tens of megabytes.

## Options for emoji

| Option                 | Pros                                            | Cons                                                                            |
| ---------------------- | ----------------------------------------------- | ------------------------------------------------------------------------------- |
| Noto, without its SVGs | Every emoji tried was drawn, including new ones | 5 MB; the file must be prepared by removing one table                           |
| Noto as published      | No preparation                                  | 25 MB                                                                           |
| Twemoji                | 1.4 MB                                          | Boxes for 1️⃣, ✓, ☐ and some added since 2022; artwork needs attribution (CC-BY) |
| Noto Emoji, monochrome | 2 MB                                            | No colour                                                                       |
