# AGENTS.md

md-export: Markdown in, other formats out (PDF, Word, HTML and PNG), through one CLI. Start with the
[product overview](docs/specs/product/overview.md) and [architecture](docs/specs/architecture/overview.md).

## Must not break

- **A document never runs code.** Only a config can add plugins, never the document or its front matter,
  and one in the current directory only if the user trusts it
  ([rules](docs/specs/architecture/configuration.md#safety)).
- **The core stays independent of the CLI**, so other front ends can use it.
- **md-export is as self-contained as possible.** It brings what it needs, and relies on no program that the user must
  have or install. An exception needs a reason ([rule](docs/specs/architecture/overview.md#self-contained)).
- **The [plugin contract](docs/specs/architecture/plugins.md) is versioned.** A breaking change needs a new version.

## How to work

- Follow [workflow and conventions](docs/specs/development/workflow.md) and the
  [documentation rules](docs/README.md).
- Specs describe the end state. Where the code differs, there is an open issue; if not, correct the spec. Read the relevant one before changing behaviour.
- Keep plans out of the docs, and [delete what nobody needs any more](docs/README.md).
- Check current versions and APIs; do not rely on memory.
- A change that users see also changes the [website](website/README.md)'s docs: those of `trunk`, and a released
  version's only [by these rules](docs/specs/operations/website.md#released-versions).
- A change that readers of a document see is also shown in one of the [examples](examples/README.md), if it suits one.
- Do not edit decision records; supersede them.
- Test through the CLI and plugin contract, not Rust internals ([strategy](docs/specs/testing/strategy.md)).
- Keep hooks quick: [10 seconds to commit, 1 minute to push](docs/specs/testing/guardrails.md#git-hooks).

Setup: [local development](docs/runbooks/local-development.md).
