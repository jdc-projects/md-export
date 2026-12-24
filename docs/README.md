# Documentation

| Directory                           | Holds                               | Rules                                                        |
| ----------------------------------- | ----------------------------------- | ------------------------------------------------------------ |
| [`specs/`](specs/README.md)         | The desired end state of the system | Living, self-contained, no repetition between specs          |
| [`decisions/`](decisions/README.md) | Choices between real alternatives   | Immutable; supersede, never rewrite                          |
| [`runbooks/`](runbooks/README.md)   | Manual steps                        | Context, execution, validation where appropriate; idempotent |

- No code lives under `docs/`.
- Specs link only to other specs. Everything else links to the specs rather than repeating them.
- Every change checks these documents for consistency. See the
  [workflow](specs/development/workflow.md#changes).
- Prefer Mermaid diagrams and tables to prose where they are easier to read.
