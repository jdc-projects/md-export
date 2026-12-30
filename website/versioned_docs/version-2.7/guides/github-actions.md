---
search_title: Make PDFs from Markdown in GitHub Actions
description: Build PDFs from the Markdown in your repository on every push, and attach them to each release, with a workflow to copy.
---

# PDFs from Markdown in GitHub Actions

Keep the Markdown in the repository, and let GitHub make the PDF, so that nobody has to remember to. You need nothing on your own computer.

Say that this is `docs/manual.md`:

````md title="docs/manual.md"
# Manual

Press the button, and wait for the light.

```mermaid
stateDiagram-v2
  Off --> On: button
  On --> Off: 10 minutes
```
````

Say what to make in `md-export.yaml`, at the top of the repository:

```yaml title="md-export.yaml"
version: 1
jobs:
  documents:
    files: ["docs/*.md"]
    output: dist
    mode: files
    strict: true
```

`strict` makes a warning fail the run, such as an image that is not there, or a link to a heading that the document does not have.

## On every push

Add this as `.github/workflows/documents.yml`:

```yaml title=".github/workflows/documents.yml"
name: Documents
on: push
permissions:
  contents: read
jobs:
  documents:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: jdc-projects/md-export@v2.7.0
      - uses: actions/upload-artifact@v7
        with:
          name: documents
          path: dist
```

Push it. On the page of the run, under "Artifacts", is a zip file with `docs/manual.pdf`. If a diagram has a mistake, the run fails, and the pull request shows the line.

## With each release

Artifacts are deleted after a while, and need a GitHub account. To give the PDFs to everybody, add them to each release. This is `.github/workflows/release-documents.yml`:

```yaml title=".github/workflows/release-documents.yml"
name: Documents of a release
on:
  release:
    types: [published]
permissions:
  contents: write
jobs:
  documents:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: jdc-projects/md-export@v2.7.0
      - run: gh release upload "$TAG" dist/docs/*.pdf --clobber
        env:
          GH_TOKEN: ${{ github.token }}
          TAG: ${{ github.event.release.tag_name }}
```

The newest manual then always has the same address: `https://github.com/you/project/releases/latest/download/manual.pdf`.

Two kinds of release do not work with this:

- **Immutable releases**, which take no files once they are out.
- **Releases that another workflow makes** with GitHub's own token, as those start no workflows. Put the steps in that workflow instead.

## More

- [What the action can do, and other CI systems](../ci.md)
- [One PDF of many files](folder-as-one-pdf.md)
