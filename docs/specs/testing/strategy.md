# Test strategy

Test features and outcomes, not implementation.

| Suite      | Covers                                                                                                                                                         |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Unit       | Logic beside the code: matching, replacing, config, precedence                                                                                                 |
| Contract   | Built-in and external plugins against the JSON Schemas; schema drift; misbehaving plugins (bad JSON, timeout, crash, missing or repeated IDs)                  |
| Security   | Discovered configs cannot start plugins; plugin paths ignore the current directory; image paths outside the root, network paths and SVG references are refused |
| Corpus     | Real documents and every supported Mermaid diagram type convert without warnings                                                                               |
| Visual     | Rendered pages against approved images, with a small tolerance                                                                                                 |
| PDF        | Text, bookmarks, metadata, accessibility tags and page count                                                                                                   |
| End to end | The built binary: arguments, exit codes, stdin and stdout, a plugin in another language                                                                        |
| Mutation   | Matching, replacing and contract validation                                                                                                                    |

- Unit, contract, security, corpus, PDF and end-to-end suites run on macOS, Linux and Windows. Visual tests run on
  all three against the same approved images. Converting twice with a fixed date on one platform gives the same bytes.
- Every fixed rendering bug adds its document to the corpus.
- Tests need no network.

## Gates

Formatting, `clippy` and compiler warnings as errors, `cargo-deny` (licences, advisories, sources),
documentation links, and every Mermaid block in `docs/` rendering. Exceptions are targeted and say why.
