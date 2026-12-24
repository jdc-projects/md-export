# md-export

Converts Markdown, including Mermaid diagrams, to other formats, starting with PDF.

In development: there is nothing to install yet. After the
[setup](docs/runbooks/local-development.md):

```bash
cargo run --release -- convert document.md
```

See the [documentation](docs/README.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The embedded fonts have [their own
licences](crates/md-export-core/fonts), and Mermaid is under the MIT licence.
