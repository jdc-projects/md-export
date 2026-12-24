# System architecture

```mermaid
flowchart LR
  md([Markdown]) --> parse[Parse] --> transform[Transforms, in order] --> render[Renderer] --> out([PDF or other])
  transform <--> mermaid[Mermaid, built in]
  transform <--> ext[External transforms]
  render <--> pdf[PDF, built in]
  render <--> extr[External renderers]
```

Every stage works on one document tree, [mdast](https://github.com/syntax-tree/mdast), plus the
images it refers to. Transforms and renderers follow the [plugin contract](plugins.md), whether
built in or external.

## Components

A Cargo workspace:

| Crate                | Responsibility                                                        |
| -------------------- | --------------------------------------------------------------------- |
| `md-export-contract` | Document tree, plugin messages and their JSON Schemas; no other logic |
| `md-export-core`     | Pipeline, parsing, config, external plugin runner, built-in plugins   |
| `md-export`          | CLI: arguments, files, terminal output and exit codes only            |

The core takes a document, a config and a way to load images, and returns bytes and warnings. It
never prints, exits or reads arguments, so a server can call it as the CLI does.

## Technology

| Concern       | Choice              |
| ------------- | ------------------- |
| Language      | Rust, latest stable |
| PDF           | Typst, as a library |
| Mermaid       | `merman`            |
| CLI           | `clap`              |
| Config        | TOML                |
| JSON, schemas | `serde`, `schemars` |
| Logs          | `tracing`           |

## Document handling

| Case                 | Behaviour                                                                                         |
| -------------------- | ------------------------------------------------------------------------------------------------- |
| Local images         | Loaded relative to the document; missing is an error                                              |
| Remote images        | Never fetched; replaced by a link, with a warning                                                 |
| Raw HTML             | `<br>` is a line break; anything else is left out, with a warning                                 |
| Front matter         | `title`, `author`, `date` and `lang` become document metadata                                     |
| Fonts                | Embedded, for the same output everywhere; system fonts fill in missing characters, with a warning |
| Text in the document | Always passed to Typst as data, never as Typst source                                             |
