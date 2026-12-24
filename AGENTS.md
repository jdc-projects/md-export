# AGENTS.md

md-export: Markdown in, other formats out (PDF first), through one CLI. Start with the
[product overview](docs/specs/product/overview.md) and [architecture](docs/specs/architecture/overview.md).

## Must not break

- **A document never runs code.** External plugins run only from a config the user names explicitly
  ([rules](docs/specs/architecture/configuration.md#trust)).
- **The core stays independent of the CLI**, so other front ends can use it.
- **The [plugin contract](docs/specs/architecture/plugins.md) is versioned.** A breaking change needs a new version.

## How to work

- Follow [workflow and conventions](docs/specs/development/workflow.md) and the
  [documentation rules](docs/README.md).
- Specs describe the end state, not the current one. Read the relevant spec before changing behaviour.
- Check current versions and APIs; do not rely on memory.
- Do not edit decision records; supersede them.

Setup: [local development](docs/runbooks/local-development.md).
