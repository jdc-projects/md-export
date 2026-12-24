# Test strategy

Test the interfaces, not the code behind them. A test should still pass if the tool were rewritten
in another language.

## Black-box suites

These run the built binary named by `MD_EXPORT_BIN` and know only its arguments, config, plugin
messages and output files.

| Suite        | Covers                                                                                                                                                         |
| ------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **CLI**      | Commands, exit codes, stdin and stdout, config and its precedence, warnings and errors                                                                         |
| **Contract** | JSON Schemas; plugins in more than one language; misbehaving plugins (bad JSON, timeout, crash, missing or repeated IDs)                                       |
| **Security** | Discovered configs cannot start plugins; plugin paths ignore the current directory; image paths outside the root, network paths and SVG references are refused |
| **Corpus**   | Real documents and every supported Mermaid diagram type convert without warnings                                                                               |
| **PDF**      | Text, bookmarks, metadata, accessibility tags, page count; the same bytes twice with a fixed date                                                              |
| **Visual**   | Rendered pages against one set of approved images shared by every platform, with a small tolerance                                                             |

- Most tests are data: a directory with the input, config, arguments and expected results. Adding one
  needs no code.
- `pytest` runs them. `pypdf` reads PDFs and `pypdfium2` draws their pages.
- Every fixed bug adds a case. Tests need no network and never assert wall-clock time.
- Changed approved images appear in the pull request. Its reviewer looks at each one and says why it
  changed.

## Code-level suites

Rust unit tests are for logic with too many combinations to cover through the binary: matching,
replacing and contract validation. Mutation tests check that those tests would notice a mistake, on
the lines a pull request changes.
