# Test strategy

Prefer tests of the interfaces to tests of the code behind them, so they survive a rewrite of it.

## Black-box suites

These live in a crate of their own, `md-export-tests`, which does not depend on the others. They run the
built binary and know only its arguments, config, plugin messages and output files.

| Suite        | Covers                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **CLI**      | Commands, exit codes, stdin and stdout, config and its precedence, warnings and errors                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| **Jobs**     | Which files each finds, in what order, and where their outputs go; links between them; failures among others                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| **Contract** | JSON Schemas; plugins in more than one language; misbehaving plugins (bad JSON, timeout, crash, missing or repeated IDs, endless `needs`); nothing left running                                                                                                                                                                                                                                                                                                                                                                                                                               |
| **Security** | Nothing in a document, its front matter or its directory, other than a trusted config, can start a plugin or change how one runs; image and requested file paths outside the root, network paths and SVG references are refused                                                                                                                                                                                                                                                                                                                                                               |
| **Upgrade**  | Each kind of install, versions, and every failure, with made-up releases on disk, whose program is md-export again or does not work                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| **Git**      | Installing and updating plugins and designs, trust, tokens, and every failure, from a real Git server on this computer, with no `git` for md-export to find                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| **Fonts**    | Installing and updating them, and every failure, from a server on this computer that answers as Google Fonts does; pages and Word files with an installed font, and converting without the network                                                                                                                                                                                                                                                                                                                                                                                            |
| **Corpus**   | Pages written for the purpose, one per feature, and every example in Mermaid's documentation, convert without errors, and only expected warnings. Includes emoji, fixed-width text and non-Latin scripts                                                                                                                                                                                                                                                                                                                                                                                      |
| **PDF**      | Text, bookmarks, metadata, accessibility tags, page count; the same bytes twice with a fixed date                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| **HTML**     | Structure, links and text of pages, and that nothing in them can run or load. Every page of the corpus is also converted to HTML and checked so.                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| **PNG**      | Images like the approved ones, which `mise run approve` replaces. Every page of the corpus is also converted, and must open or be refused as too large                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| **Word**     | Structure, links and text of files, and the rules that Word itself has: names and numbers that are there once, the order of elements, what cells and lists must have, and no field or link that loads. Every page of the corpus is also converted and checked so                                                                                                                                                                                                                                                                                                                              |
| **Designs**  | A page with all that a document can hold in each design, in every format, and with somebody's own colours; the `designs` commands                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| **Layout**   | Every page of a demanding document in each design, on large and small paper, with and without a cover: no letter is off the page, on another or too pale to read, and a cover is one page                                                                                                                                                                                                                                                                                                                                                                                                     |
| **Same**     | Every page of the corpus and the designs says the same in PDF, HTML and Word: text, headings, items with their numbers, cells, links and where they lead (in a PDF, the page), notes, pictures and warnings, and no word of the Markdown is lost without a warning. Differences that are meant are on a short list, with reasons                                                                                                                                                                                                                                                              |
| **Random**   | Random documents, sensible and damaged, in every format: no crash, and what the corpus is checked for. A few with fixed seeds in each run, and many with new ones every week, which opens an issue if one fails. A failure prints the seed and a short document                                                                                                                                                                                                                                                                                                                               |
| **Terminal** | Progress, what a conversion says and Ctrl-C, by what is on the screen of a terminal of the system, on each of them                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| **Timing**   | Jobs of every kind, with a plugin that answers after a random time, leave the same files, messages and exit code as one document at a time, also with few open files. After Ctrl-C at a random moment, each file is the earlier one or whole. A few seeds in each run, more every week. `MD_EXPORT_AT_ONCE`, which is only for tests, is the number of processors to go by                                                                                                                                                                                                                    |
| **Looks**    | HTML pages in one version of one browser, in a container: each design, on a screen and a telephone, light and dark, against approved pictures. Every page of the corpus and the designs: none is wider than the window, no text is on other text, and it follows WCAG's rules as far as `axe-core` can tell, such as for contrast. What is in pictures is not looked at here. Word files as LibreOffice lays them out, by the rules of the layout suite, with no text lost, and each design against an approved picture. Word itself can differ, so people still look there after big changes |
| **Visual**   | Rendered pages against one set of approved images shared by every platform, with a small tolerance for the edges of letters                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

- Most tests are data: a directory with the input, config, arguments and expected results. Adding one
  needs no code.
- The test task builds everything first, lays it out as a release would be, and passes the path of `md-export` in `MD_EXPORT_BIN`. Without it the tests
  fail, so they never run against a stale build.
- Each case has a user config directory of its own. The global one cannot be moved, so the tests stop if the computer has a global config, and choosing it is tested in code.
- `datatest-stable` runs a test for each case's `case.toml`. `lopdf` and `pdf-extract` read PDFs (text is
  compared without whitespace), and `hayro` draws their pages.
- What somebody looks for in a picture, such as letters on others, is a rule in the layout suite if it can be one. Approved pictures and
  people's eyes are for style, which has no rule.
- `mise run test-looks` runs the suite that needs a container, with Podman or Docker, which CI does on Linux. The others need none.
- Every fixed bug adds a case. Tests need no network and never assert wall-clock time.
- Changed approved images appear in the pull request. Its reviewer looks at each one and says why it
  changed.

## Install scripts

`scripts/install.test.ts` runs each script as a user would, with small made-up releases read from disk. The release
workflow runs the same tests with the real archives: on macOS, on Windows with both PowerShells, and in containers of the
oldest and newest supported Linux systems. They also upgrade a real md-export with `md-export upgrade`: the one built in
`target/dist`, or that of the real archive.

`scripts/test-linux-packages.sh` runs the website's own commands for `apt` and `dnf` in containers of the oldest and newest systems
supported: it installs, updates from an older version, converts a document and removes. An index that somebody else signed must be refused.

`scripts/check-published.test.ts` tries the [check of a published release](../operations/releases.md) on pretend ones, right and wrong.

## GitHub action

The Action workflow uses the action as others would, on Linux only. `scripts/action.test.ts` checks that GitHub would find the line of what
md-export really prints.

## Website

`website/tests` checks the [website](../operations/website.md)'s docs of `trunk` against the program: the files they show
convert, the command reference is what `--help` says, and each of our plugins' options and defaults are those in its
manifest. The picture of the example is an approved page of the suites above, and those of the guides are made from the files
they show. The specs name every command and part of a release. Each page of `trunk` and of the latest release has
a description.

They also make the [examples](../operations/website.md#examples) without a warning, compare the pictures of them, and check that each
transform changes one of them, each renderer writes one, and each design has one in each format.

Building the website checks what it has for AI agents: `llms.txt` lists every page, and each page's Markdown is that of its own version, with
links that work. It also checks that search engines are offered the latest release's docs, all of them and no others.

## Our own docs

`md-export.yaml`, at the top of the repository, has a job for the website's docs and one for these specs. Building
`target/dist` runs the first, so a page that gives a warning stops every build, and CI runs both on Linux and keeps the
results. A change to these specs alone builds nothing, so what it breaks shows in the next change to code.

## Code-level suites

Rust unit and integration tests are for what is awkward to cover through the binary: logic with many
combinations, such as matching, replacing and contract validation, and use of the core as a library.
Mutation tests cover matching, replacing and contract validation only, on the lines a pull request
changes.
