---
description: Make your documents on each push with md-export in GitHub Actions or another CI system.
---

# In CI

This GitHub Actions workflow makes the PDFs of the [jobs](jobs.md) in a repository's config on each push, and keeps them for
download:

```yaml
name: Documents
on: push
permissions:
  contents: read
jobs:
  documents:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - name: Install md-export
        run: |
          curl -fsSL https://github.com/jdc-projects/md-export/releases/download/v2.2.1/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - name: Make the documents
        run: |
          export SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
          md-export
      - uses: actions/upload-artifact@v7
        with:
          name: documents
          path: dist
```

- **Name a version** in the address, as here, so that a new one does not change your documents unasked.
- **`SOURCE_DATE_EPOCH`** makes the [same commit give the same file](command-line.md#the-same-file-every-time).
- **`strict: true`** in a job, or `--strict`, fails on warnings, such as a link that leads nowhere.
- **If the config takes plugins from Git**, run `md-export trust add github.com/someone` for each owner, then
  `md-export install --yes`. Keep `md-export.lock` in the repository, so that each run gets the same ones.
- **If the config names [fonts](fonts.md#from-google-fonts)**, `md-export install --yes` gets those too, and no trust is needed.
- **If the config adds plugins from a folder**, run `md-export trust add .` first. On pull requests from people you don't know, that runs
  their code.

Elsewhere, the same commands work on any Linux with `curl` and [new enough libraries](install.md).
