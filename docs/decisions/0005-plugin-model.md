# 0005: Plugins as separate programs exchanging JSON

**State:** decided

## Context

Plugins must not be tied to Rust, may need their own runtimes, and must still run through the one CLI.

## Decision

An external plugin is any command that reads a versioned JSON request on stdin and writes a response on stdout, as mdBook preprocessors do. Built-in plugins use the same types without a process.

## Options

| Option                  | Pros                                              | Cons                                                          |
| ----------------------- | ------------------------------------------------- | ------------------------------------------------------------- |
| Separate programs, JSON | Any language or runtime; simple; crashes isolated | Process start-up per plugin; runs with the user's permissions |
| WebAssembly             | Sandboxed; one file for all platforms             | Harder to write; awkward for Node, Python or browsers         |
| Rust dynamic libraries  | Fast                                              | Rust only; no stable ABI                                      |
| Compiled in only        | Simplest                                          | Every plugin must be Rust and in this repository              |
