# 0018: `html5ever` for the HTML in Markdown

**State:** decided

## Context

On GitHub an element may start in one piece of HTML and end in another, with Markdown between, and much of that HTML is broken. GitHub makes HTML of the whole document, and reads that as a browser would. The parts then have to become nodes that every renderer and plugin knows.

## Decision

`html5ever`, which follows the HTML standard. Its tree builder is given the elements that the Markdown would become, and the document's own tags between them, so all of them are ended and moved by the same rules. `rehype-raw` does the same in JavaScript. Tags that have no use never reach it. What Markdown cannot say goes in a node's `data`, which plugins that do not know it ignore, so version 1 of the contract stays.

## Options

| Option                                           | Pros                                                                                       | Cons                                                                                            |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------- |
| `html5ever`, fed with elements                   | The same result as GitHub, even for broken HTML; Markdown's nodes and their positions stay | 8 more small libraries                                                                          |
| `html5ever`, fed with the whole document as HTML | Simplest                                                                                   | Loses what HTML has no place for, such as positions, tasks and formulas                         |
| Matching tags ourselves                          | No library                                                                                 | Another set of rules for broken HTML, which would never quite match                             |
| New types of node                                | Tidier than `data`                                                                         | A plugin that does not know a type fails, or loses its words, so the contract needs a version 2 |
