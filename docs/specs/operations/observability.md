# Observability

- Structured logs through `tracing`, to stderr only, so stdout can carry output. Warnings show by
  default; `-v` adds stage timings, `-vv` detail, and `--log-format json` is for machines.
- Each conversion is a span with a child for parsing, each transform and rendering, recording
  duration, node count and plugin name. Plugin stderr is logged under its plugin's name.
- Document content is never logged.
- The core only emits spans. Each front end decides where they go, so a server can export them
  through OpenTelemetry without changing the core.
- No telemetry leaves the user's machine.

| Exit code | Meaning                                  |
| --------- | ---------------------------------------- |
| 0         | Converted, perhaps with warnings         |
| 1         | The document could not be converted      |
| 2         | Wrong arguments or config                |
| 3         | A plugin is missing, broken or timed out |

`--strict` turns warnings into failures.
