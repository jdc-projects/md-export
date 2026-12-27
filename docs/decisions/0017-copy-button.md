# 0017: Our own button to copy a page of the website

**State:** decided

## Context

Each page of the website's docs should have a button that copies it as Markdown. `docusaurus-plugin-llms` already writes that Markdown when the
website is built, but has no button. We prefer libraries to our own code.

## Decision

A small component of our own, which copies the file that the build wrote, and links to it.

## Options

| Option                                     | Pros                                                            | Cons                                                                                                                                                                                           |
| ------------------------------------------ | --------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Our own component                          | Copies exactly the page's Markdown; says when it has; one press | About 40 lines to maintain                                                                                                                                                                     |
| `docusaurus-plugin-copy-page-button` 0.8.7 | Nothing to write; well used                                     | Makes Markdown again from the HTML, wrongly: tables lose the line under their heading, and code that holds code ends early. Does not say that it copied. No name for screen readers on a phone |
| `docusaurus-markdown-source-plugin` 2.4.0  | Nothing to write; copies a file, and links to it from the HTML  | Writes its own Markdown files, where the links between our pages lead nowhere                                                                                                                  |
