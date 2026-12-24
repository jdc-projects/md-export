# 0013: Every plugin a separate program

**State:** decided

## Context

Supersedes [0005](0005-plugin-model.md), which had external plugins as separate programs but compiled ours in. The core therefore knew Mermaid and PDF by name, and our plugins did not prove the route that others must use.

In a trial, both became separate programs. Every black-box case passed on macOS, Linux and Windows, and no approved page changed. On an Apple silicon Mac:

|                                  | Compiled in | Separate         |
| -------------------------------- | ----------- | ---------------- |
| Text only                        | 12 ms       | 14 ms            |
| One small diagram                | 178 ms      | 81 ms            |
| 127 diagrams                     | 426 ms      | 286 ms           |
| A 17 MB image                    | 268 ms      | 335 ms           |
| First run after installing       | 1.0 s       | 2.9 s            |
| Download, and size once unpacked | 25, 65 MB   | about 99, 215 MB |

The times are the median of five runs. The sizes are with Bun 1.5.0 and the times with 1.4.5, which 1.5.0 matched, except the first run, which is with 1.5.0.

## Decision

Every plugin is a program that reads a versioned JSON request on stdin and writes a response on stdout. The core names none. A default config that we ship lists ours, and the user's goes on top. With no plugin built in, order can no longer depend on that, so each has a `priority`. The alternative, one list of every transform in order, had to be repeated in full to move one. md-export, our plugins and the Bun runtime are one release.

Plugins run with the user's permissions, without a sandbox. A document still cannot run code, but a bug in a plugin could now do more harm than in the engine that Mermaid had to itself.

## Options

| Option                            | Pros                                                    | Cons                                                                    |
| --------------------------------- | ------------------------------------------------------- | ----------------------------------------------------------------------- |
| Every plugin a program            | One route for all plugins; small core; crashes isolated | A folder instead of one file; bigger download; slower with large images |
| Ours compiled in                  | One small file                                          | Two routes, of which ours is not the one others use                     |
| Every plugin a program, sandboxed | Also limits the harm a plugin's bug could do            | Different work on each system; comparable tools do not                  |
