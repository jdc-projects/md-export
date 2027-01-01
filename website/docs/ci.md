---
search_title: Convert Markdown in GitHub Actions and CI
description: Make your documents on each push with md-export in GitHub Actions or another CI system.
---

# In CI

## GitHub Actions

This workflow makes the PDFs of the [jobs](jobs.md) in a repository's config on each push, and keeps them for download:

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
      - uses: jdc-projects/md-export@v2.9.1
      - uses: actions/upload-artifact@v7
        with:
          name: documents
          path: dist
```

The action is made for Linux runners. It should work on those with macOS and Windows too, but we do not test that. It installs the md-export of the version that you name, with the plugins, designs and fonts that the config
uses, and runs the jobs. The first few warnings and errors, as many as GitHub allows, appear on their lines in a pull request. In a container, it
needs `bash` and `curl`, and `git` for the date.

| `with`   | What it does                                                                                    | Default                                    |
| -------- | ----------------------------------------------------------------------------------------------- | ------------------------------------------ |
| `job`    | Runs only this job                                                                              | Every job                                  |
| `run`    | `false` only installs, for steps of your own                                                    | `true`                                     |
| `config` | The config file, such as `docs/md-export.yaml`                                                  | The one at the top of the repository       |
| `trust`  | Who may bring plugins, one on each line: `github.com/someone`, or `.` for the repository itself | Nobody, except those that md-export brings |

- **Use it as often as you like in a job.** It installs a version only once, and later steps can run `md-export` too:

  ```yaml
  - uses: jdc-projects/md-export@v2.9.1
    with:
      run: false
  - run: md-export convert notes.md -o notes.pdf
  ```

- **Name a version in full**, so that a new one does not change your documents unasked. Dependabot can suggest new ones.
- **Trust holds for that step only.** A later step of your own that uses such plugins needs `md-export trust add` too.
- **Trusting plugins lets them run** as part of the workflow. With `.`, that includes plugins which a pull request adds, also from people you
  don't know.
- **The same commit gives the same files**, as the action sets [`SOURCE_DATE_EPOCH`](command-line.md#the-same-file-every-time) to its date, unless you do.
- **Keep `md-export.lock` in the repository**, if there is one, so that each run gets the same plugins, designs and fonts. The action also keeps those between
  runs.
- **`strict: true`** in a job fails on warnings, such as a link to a heading that the document does not have.

To put the version of a release in your documents, run md-export yourself with [`--set`](variables.md#the-version-from-ci):

```yaml
- uses: jdc-projects/md-export@v2.9.1
  with:
    run: false
- run: md-export --set version="$GITHUB_REF_NAME"
```

## With the container image

Where Docker or Podman is, the [image](install.md#with-docker-or-podman) needs no installation. As a step in GitHub Actions:

```yaml
- run: docker run --rm --user "$(id -u):$(id -g)" -v "$PWD:/work" ghcr.io/jdc-projects/md-export-cli:2.9.1
```

As a job in GitLab CI, on a runner that allows Docker in Docker, as GitLab's own do:

```yaml
documents:
  image: docker:29
  services: [docker:29-dind]
  script:
    - docker run --rm -v "$PWD:/work" ghcr.io/jdc-projects/md-export-cli:2.9.1
  artifacts:
    paths: [dist]
```

The image has no shell, so it cannot be the `image` or `container` of a job itself.

## Elsewhere

On any Linux with `curl` and [new enough libraries](install.md):

```bash
curl -fsSL https://github.com/jdc-projects/md-export/releases/download/v2.9.1/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
export SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
md-export install --yes
md-export
```

- **`md-export install --yes`** gets the plugins, [designs](designs.md#for-several-projects) and [fonts](fonts.md#from-google-fonts) that the config takes from elsewhere. For plugins from Git, first run
  `md-export trust add github.com/someone` for each owner.
- **If the config adds plugins from a folder**, run `md-export trust add .` first. On pull requests from people you don't know, that runs
  their code.
