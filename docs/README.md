# Documentation

| Directory                           | Holds                               | Rules                                                        |
| ----------------------------------- | ----------------------------------- | ------------------------------------------------------------ |
| [`specs/`](specs/README.md)         | The desired end state of the system | Living, self-contained, no repetition between specs          |
| [`decisions/`](decisions/README.md) | Choices between real alternatives   | Immutable; supersede, never rewrite                          |
| [`runbooks/`](runbooks/README.md)   | Manual steps                        | Context, execution, validation where appropriate; idempotent |

- No code lives under `docs/`.
- Specs link only to other specs. Everything else links to the specs rather than repeating them.
- **No plans, progress or history.** What is still to do is an issue, and what was done is in the changelog. A spec says how something is, without "later" or "planned".
- **Every change searches these documents, the READMEs and the website's docs** for what it adds, renames or removes, and for lists of its kind, such as of
  plugins or commands. It corrects what is no longer true, and deletes a part or page that nobody needs any more. See the
  [workflow](specs/development/workflow.md#changes).
- Prefer Mermaid diagrams and tables to prose where they are easier to read.
