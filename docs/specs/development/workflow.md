# Workflow and conventions

## Tickets

GitHub issues. Each is a full vertical slice of functionality across every part it touches (contract,
core, CLI, plugins, tests, observability, documentation and any infrastructure).

Sections, in order:

| Section                 | Holds                                                                        |
| ----------------------- | ---------------------------------------------------------------------------- |
| **Context**             | Why the work is needed                                                       |
| **Description**         | The work required                                                            |
| **Detail**              | Low-level directions; only when useful and out of place in the documentation |
| **Tests**               | Tests to add or change; a starting point, not an exhaustive list             |
| **Acceptance criteria** | What must be true to close it                                                |
| **References**          | Links to specs, decisions and external documentation                         |

## Changes

- Everything reaches `trunk` through a pull request, with the
  [gates](../testing/guardrails.md) passing locally and in [CI](ci.md). Stack
  related ones with `gh stack` where it helps.
- The author reviews each pull request adversarially, with sub-agents where useful: try to break it,
  not to confirm it. Fix the relevant findings, then merge once the review approves it.
- A change that users or plugin authors would notice adds a line to "Unreleased" in the
  [changelog](../operations/releases.md#changelog).
- One that readers of a document would see is also shown in one of the [examples](../operations/website.md#examples), where it suits one.
- Documentation is searched and corrected in the same change, also where only a list or a word is no longer true.
- What a spec says and the code does not do has an open issue. Without one, the spec is wrong: correct it, or delete that part.

## Conventions

- Use the latest stable or LTS versions, checked at the time, not remembered.
- Pin packages to major versions (`"1"`); below 1.0 pin to the minor (`"0.15"`). Tools and
  actions are pinned exactly. The lockfile is committed.
- Prefer well-used, well-supported libraries to custom code. Record any exception as a decision.
- Use Rust, except for what is better off with a library in another language, as Word files, diagrams, charts and maths are, and
  for small plugins. Those are in TypeScript: Rust would save only a few milliseconds each, and they show that the way we suggest to others works.
- In what Bun runs, use its own library by default, and Node's where that is better, such as simpler.
- Verify facts by reading, searching or running, not from memory.
- Version every API, interface and file format.
- Keep it simple; write one line where one will do.
- Comments explain why, never current state or work in progress.
- Do not repeat information; reference it.
- Use a README for information local to a directory.
- Testing, observability and monitoring are part of each change, not a follow-up.
- Fix warnings; fail on them where possible, with targeted exceptions.
