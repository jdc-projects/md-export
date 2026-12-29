# Performance

`mise run performance` measures how the release build copes with documents of many kinds and sizes, up to thousands of files. It
only informs: nothing fails if md-export becomes slower.

- **What it converts** is made by a script and is the same each time: a page to each format, a book of 300 chapters, a long table, hundreds
  of drawings, large pictures, thousands of short files, many files as one document, and many small jobs. `scripts/performance-scenarios.ts` has them all.
- **As a user has it:** the whole program with its plugins, through the command line, with a configuration folder of its own.
- **Time** is that of the middle one of up to five runs, but of a single one if it takes more than 20 seconds. **Memory** is the most that md-export and its plugins had at the same moment,
  measured in a run of its own, as watching slows it down. Memory that programs share counts for each, and a peak of a few milliseconds can be missed. **Output** is the size of what it wrote.
- **A failure is a result**, as is taking longer than the scenario's limit. The others still run.
- **Only results of the same run can be compared**, as computers differ, and so do GitHub's from day to day. So the version before is measured
  in turn with the new one. Differences of a few percent mean nothing.

## With each release

The [Release workflow](../operations/releases.md) measures the Linux x86-64 archive and the latest release on the same runner.
The table is in the release's notes, and `performance.json`, with each run and the computer, is one of its files, for programs to read. A release goes on without them if measuring fails or takes more than 30 minutes.

## By hand

macOS and Linux only.

| Command                                                        | What it does                                         |
| -------------------------------------------------------------- | ---------------------------------------------------- |
| `mise run performance`                                         | All of it, in several minutes                        |
| `mise run performance -- --quick`                              | The small ones, in less than a minute after building |
| `mise run performance -- huge jobs`                            | Those scenarios                                      |
| `mise run performance -- --before /opt/homebrew/bin/md-export` | Compares with another md-export                      |

The results are in `target/performance`.
