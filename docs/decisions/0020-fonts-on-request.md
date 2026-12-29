# 0020: Fonts on request

**State:** decided. Supersedes the part of [0012](0012-fonts.md) on other scripts

## Context

The embedded fonts have no Chinese, Arabic and many other scripts. With fonts of the computer, the same document looks different on each, or shows boxes.

## Decision

A config names fonts from Google Fonts, and `md-export install` gets them, at the version and with the checksum in the lock file. They come before the computer's own, which are still used for letters that nothing else has.

## Options

| Option                    | Pros                                       | Cons                                                  |
| ------------------------- | ------------------------------------------ | ----------------------------------------------------- |
| Google Fonts, on request  | The same everywhere; open licences; pinned | Needs the network once                                |
| Embed more fonts          | Nothing to install                         | Tens of megabytes for everybody                       |
| Only the computer's fonts | Nothing to build                           | Looks different on each computer, and in CI has boxes |
