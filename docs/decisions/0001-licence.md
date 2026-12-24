# 0001: MIT or Apache-2.0

**State:** decided

## Context

The repository started under GPL-3.0, with no code or outside contributors. The core is meant to be embedded in other programs.

## Decision

Dual-license under MIT or Apache-2.0, at the user's option.

## Options

| Option            | Pros                                                       | Cons                                                |
| ----------------- | ---------------------------------------------------------- | --------------------------------------------------- |
| MIT or Apache-2.0 | Rust convention; easy to embed; Apache adds a patent grant | Allows closed-source forks                          |
| MIT               | Shortest                                                   | No explicit patent grant                            |
| GPL-3.0           | Distributed derivatives stay open                          | Distributed programs embedding the core must be GPL |
