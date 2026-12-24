# md-export

Converts Markdown, including Mermaid diagrams, to other formats, starting with PDF.

In development: there is nothing to install yet. After the
[setup](docs/runbooks/local-development.md):

```bash
mise run dist
target/dist/md-export convert document.md
```

This is a development build, so large documents take longer than they will in a release.

See the [documentation](docs/README.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. md-export comes with
others' work under its own terms: fonts under [several licences](crates/md-export-text/fonts), Mermaid under the MIT
licence, and Bun under the MIT licence with parts under the [LGPL and others](https://bun.sh/docs/project/license).
