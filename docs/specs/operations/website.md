# Website

https://md-export.jdc-projects.dev explains md-export to those who use it or write plugins for it. These specs are for those
who work on it.

- **Docusaurus** builds it, and GitHub Pages serves it. It loads nothing from other sites, and its search runs in the browser.
- **Each minor release has its own docs**, and so does `trunk`. Visitors see the latest release unless they choose another,
  which then says that it is not the latest.
- **Every merge to `trunk` that changes it publishes it**, so a [change to a released version's docs](#released-versions) needs no release.
- **What it says is [tested](../testing/strategy.md#website)**, for `trunk` only: a release's docs are a copy of what was
  tested with it.
- **Each page describes itself** in a sentence, for search results and link previews. Its title there says what it is for, such as "Markdown to PDF", where its
  heading does not say enough alone.
- **The [changelog](releases.md#changelog)** is a page of it.
- **Only the latest major version is supported.** The docs of others are removed, as search engines went on showing them. Their addresses
  lead to the same page of the latest, and a page on older versions links to them on GitHub.
- **AI agents can read it.** `/llms.txt` lists each page of the latest release with its description, `/llms-full.txt` holds them all, and each page
  of the docs is also there in Markdown, which its HTML links to. Other versions have the same under their own addresses, so nothing unreleased is at
  a release's address.
- **Each page of the docs has a button that copies its Markdown**. Nothing sends a page to an AI service.
- **Search engines are asked to leave out all but the latest release's docs**, as the others say much the same. The pages of `trunk` and of older versions do so themselves,
  and `robots.txt` for their Markdown, which AI agents that follow it then leave out too. They are not in the sitemap. A new release needs nothing more for this.
- **Old versions go in time.** GitHub Pages allows 1 GB for a site and 10 minutes to publish it.

## Logo

A page with a `#`, as Markdown makes a heading. It has no name in it, and stands before the name where there is room.

- **`website/static/img/logo.svg` is the source**, for the website and the README. `website/preview.svg` is the picture that shared links show, with the logo,
  name and tagline. Its words are shapes, so a new tagline has to be drawn again: an SVG with text in Arimo, converted to Word by md-export, comes out as shapes.
- **Every other file is made from these two** when the website is built, and is not in the repository: `favicon.ico`, the icon for the home screen of
  phones, and the preview as a PNG.
- **The website's main colour** is the logo's.
- **GitHub's own preview** of the repository is the same picture, which an administrator uploads in its settings.
- Documents that md-export makes do not have it.

## Examples

`examples/`, at the top of the repository, has whole documents that show what md-export can do, and configs that make them. A page of the website shows them.

- **Every transform and renderer of ours is in one**, and [a test](../testing/strategy.md#website) fails for one that is not. What it cannot see, such as a new
  setting, is for whoever adds it to show.
- **The documents to open are what the latest release makes of its own examples**, each time the website is published. So nothing unreleased is there, and none of
  them are in the repository. The pictures are, as part of each version's docs.
- **The name of an output never changes**, and none is removed, as the docs of older versions link to it. Those of a new example work once it is released.
- **They use the settings that people start with**, and nothing that only we have.

## Released versions

A released version's docs describe the latest release of that version. They change after it only if what they then say is
true of that release, for somebody who installs it today.

| Change                                                                                      | Released docs                      |
| ------------------------------------------------------------------------------------------- | ---------------------------------- |
| A mistake, or something unclear                                                             | Yes                                |
| Something outside the program that works with that release, such as a new way to install it | Yes                                |
| A warning or advice that applies to it, such as a known fault or how to report one          | Yes                                |
| The order of the menu, without a change to what the pages say                               | Yes, for the latest version        |
| A feature, option, default or message that is not in that release                           | No: it comes with the next release |
| What a patch release changes                                                                | With that release, not before      |

- **The files that pages quote** are copied into them when the version is made, so they stay as they were.
- **If in doubt, leave it out.** It then comes with the next release.
- **Every change goes in `docs/` too**, if it still applies.
- **The pull request says** which released versions it changes, and why.
- **What all versions share**, such as the tagline, must be true of the latest release.
