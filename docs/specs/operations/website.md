# Website

https://md-export.jdc-projects.dev explains md-export to those who use it or write plugins for it. These specs are for those
who work on it.

- **Docusaurus** builds it, and GitHub Pages serves it. It loads nothing from other sites, and its search runs in the browser.
- **Each minor release has its own docs**, and so does `trunk`. Visitors see the latest release unless they choose another,
  which then says that it is not the latest.
- **Every merge to `trunk` that changes it publishes it**, so a correction to a released version needs no release.
- **What it says is [tested](../testing/strategy.md#website)**, for `trunk` only: a release's docs are a copy of what was
  tested with it.
- **The [changelog](releases.md#changelog)** is a page of it.
- **Old versions go in time.** GitHub Pages allows 1 GB for a site and 10 minutes to publish it.
