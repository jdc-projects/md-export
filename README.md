# md-export

Converts Markdown, including Mermaid diagrams, to other formats, starting with PDF.

In development: Mermaid diagrams are not drawn yet, and there is nothing to install. After the
[setup](docs/runbooks/local-development.md):

```bash
cargo run --release -- convert document.md
```

See the [documentation](docs/README.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The embedded fonts have [their own
licences](crates/md-export-core/fonts).
