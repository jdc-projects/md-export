# Releases

| Platform | Architectures |
| -------- | ------------- |
| macOS    | arm64, x86-64 |
| Linux    | arm64, x86-64 |
| Windows  | x86-64        |

- Semantic versioning. The plugin contract and config carry versions of their own.
- A version tag builds, tests and publishes an archive for each platform to GitHub Releases, with checksums and
  build provenance. `cargo-dist` generates the workflow, if it can package the [whole folder](../architecture/overview.md#installation).
- Each release includes the plugin JSON Schemas and third-party licences, including those of Mermaid, Bun and the
  embedded fonts.
- Download size is recorded per release; an unexplained jump blocks it.
