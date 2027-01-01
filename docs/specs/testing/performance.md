# Performance

`mise run performance` measures how the release build copes with documents of many kinds and sizes, up to thousands of files. It
only informs: nothing fails if md-export becomes slower, but [a release that got worse](#what-got-worse) opens an issue.

- **What it converts** is made by a script and is the same each time: a page to each format, a book of 300 chapters, a long table, hundreds
  of drawings, large pictures, thousands of short files, many files as one document, and many small jobs. `scripts/performance-scenarios.ts` has them all.
- **As a user has it:** the whole program with its plugins, through the command line, with a configuration folder of its own.
- **Time** is that of the middle one of up to five runs, or fewer for what takes long. **Memory** is the most that md-export and its plugins had at the same moment,
  that in the middle of up to three runs of their own, as watching slows them down. `performance.json` also has what each program had at that moment, and the time that
  processors worked for all of them together. On Linux that is the work of the whole control group, so the workflow gives it one of its own. On macOS it leaves out a program that a plugin started and did not wait for. Memory that programs share counts for each, and a peak of a few milliseconds can be missed. **Output** is the size of what it wrote.
- **A failure is a result**, as is taking longer than the scenario's limit. The others still run.
- **Only results of the same run can be compared**, as computers differ, and so do GitHub's from day to day. So the version before is measured
  in turn with the new one. Differences of a few percent mean nothing.

## With each release

The [Release workflow](../operations/releases.md) measures the Linux x86-64 archive and the latest release on the same runner.
The table is in the release's notes, and `performance.json`, with each run and the computer, is one of its files, for programs to read. A release goes on without them if measuring fails or takes more than 30 minutes.

### What got worse

`scripts/performance-worse.ts` lists what fails but did not in the latest release, and what takes more memory or processor time, if that is more than chance: at least 10%, and at least 15 MB or 0.01 s. When
a version is compared with itself on GitHub's computers, nothing passes both limits. Time by the clock is left out, as it can differ much more from run to run.

- **In the pull request of a release** the list is in the summary of its Release run, with a warning, so that somebody can look before it is published.
- **Once it is published**, it becomes an issue to find out why.
- **It stops neither.** More memory can be worth it, and then the issue is closed with the reason.

## By hand

macOS and Linux only.

| Command                                                        | What it does                                         |
| -------------------------------------------------------------- | ---------------------------------------------------- |
| `mise run performance`                                         | All of it, in several minutes                        |
| `mise run performance -- --quick`                              | The small ones, in less than a minute after building |
| `mise run performance -- huge jobs`                            | Those scenarios                                      |
| `mise run performance -- --before /opt/homebrew/bin/md-export` | Compares with another md-export                      |

The results are in `target/performance`.

## Why it takes so much

`mise run profile` shows which functions take the time or hold the memory, in each program of a conversion. It is for developers, on macOS and Linux.

| Command                                   | What it does                                                         |
| ----------------------------------------- | -------------------------------------------------------------------- |
| `mise run profile -- page.md -o page.pdf` | Time. The options are those of `md-export convert`                   |
| `mise run profile -- --memory page.md`    | What was held when a program had the most, by where it was asked for |
| `mise run profile -- pictures`            | The same for a scenario of the performance test                      |

It prints the functions that took the most, by themselves and with all that they called. That and all the rest is in `target/profile`; the last line
says how to look at it in a browser. Nothing is opened or uploaded.

- **Time in every program:** [samply](https://github.com/mstange/samply). It counts only time on a processor, so not waiting.
- **Time in our template for PDFs:** Typst's own timings, by file and line.
- **Time in our scripts:** Bun's profile, by function. Bun itself has no names for its functions.
- **Memory in our Rust programs:** [heapscope](https://github.com/stephenberry/heapscope). On Linux it needs `llvm-symbolizer` or `addr2line` to find names. For Bun there is
  only its total, in the performance test.
- **A build of its own,** in `target/profiling`: a release with the names of functions and the feature `profile`. A release has none of it, and heapscope has
  much unsafe code and is new, so it must stay so.
- **Memory with heapscope is what the program asked for.** The performance test measures what the system gave it, which is more, and counts what programs share.
