# Releases

| Platform | Architectures |
| -------- | ------------- |
| macOS    | arm64, x86-64 |
| Linux    | arm64, x86-64 |
| Windows  | x86-64        |

- Semantic versioning. The plugin contract and config carry versions of their own.
- A version tag builds, tests and publishes every binary to GitHub Releases, with checksums and
  build provenance. `cargo-dist` generates the workflow.
- Each release includes the plugin JSON Schemas and third-party licences, including those of Mermaid and the
  embedded fonts.
- Binary size is recorded per release; an unexplained jump blocks it.
