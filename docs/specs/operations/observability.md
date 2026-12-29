# Observability

- Structured logs through `tracing`, to stderr only, so stdout can carry output. Warnings show by
  default; `-v` adds stage timings, `-vv` detail, and `--log-format json` is for machines.
- **In a terminal**, md-export also shows progress after half a second, in one line without colours that is gone at the end, after a failure and, except on Windows, after Ctrl-C. It counts the
  files of all jobs, and names the one that has taken the longest. It ends with what was made, where, and how long that took. Both are only for people: not
  in a pipe, a file or with `--quiet`, and progress not with `-v`. With `--log-format json`, a record with level `INFO` says what was made, if anything was: its `files` and `jobs` count only that. Windows does not say how wide the terminal is, so progress is for 80 columns there.
- Each conversion is a span with a child for parsing, each transform and rendering, recording
  duration, node count and plugin name. Plugin stderr is logged under its plugin's name.
- md-export never logs document content, beyond the short names that locate a problem: an image path, a
  link to a missing heading, an HTML tag that has no use, a bad front matter value, a missing character or
  the part of a diagram that is wrong, cut to 300 characters. A plugin might, in its stderr, which is shown only with `-vv`
  or when the plugin fails.
- The core only emits spans. Each front end decides where they go, so a server can export them
  through OpenTelemetry without changing the core.
- No telemetry leaves the user's machine. The [release spec](releases.md#upgrades) says what uses the network.

| Exit code | Meaning                                                            |
| --------- | ------------------------------------------------------------------ |
| 0         | Done, perhaps with warnings                                        |
| 1         | The document could not be converted, or md-export not upgraded     |
| 2         | Wrong arguments or config                                          |
| 3         | A plugin is missing, broken, such as in its manifest, or timed out |

`--strict` turns warnings into failures, with exit code 1.
