# Configuration

One YAML or TOML file covers styling, behaviour and plugins. Everything has a default, so none is needed.

```yaml
version: 1
on_error: fail # or warn
design: modern # how documents look, in every format
picture_resolution: 300 # pixels per inch, or original
fonts: [Inter] # from Google Fonts, for `font` options to name
upgrade_check: false # never look for a newer md-export

plugins:
  pdf:
    options:
      paper: a4
      margin: 20mm
  mermaid:
    options:
      theme: neutral
  plantuml:
    path: ./plugins/plantuml
    enabled: true # the default, unless the manifest says otherwise
    priority: 10 # higher runs first; the default is 0, unless the manifest says otherwise
    timeout: 60s # the default, unless the manifest says otherwise
    options:
      theme: plain
```

Every plugin is configured the same way, including those that ship with md-export. Relative paths resolve against the config
file's directory. An unknown key is an error, and `version` is required.

- **Names:** the key must equal the name in the plugin's manifest.
- **`path`** is the plugin's directory. It, or [`git`](#plugins-from-git), is needed for any plugin that the
  [default config](#default-config) does not list, and replaces one that it does.
- **Options** belong to the plugin. The core merges the user's over the
  [plugin's defaults](plugins.md#defaults) without knowing what any of them mean.
- **`priority`** is a whole number. Transforms run from the highest to the lowest, and those with the same one by
  name. If two want the same node, the first gets it, and the next sees what the first made of it. If two renderers write the same format, the higher one does. Among enabled plugins, two with equal priorities that match the same code block language, or write the same format, are an error.
  A plugin that produces Mermaid needs a higher priority than `mermaid`.
- **`timeout`** is a time such as `"90s"` or `"5m"`, up to 24 hours.
- **`design`** is a name, a folder, or a table that changes one: [designs](designs.md).
- **`on_error`** covers errors a transform reports for a node: `warn` keeps that node unchanged. A
  plugin that itself fails, or a renderer error, always stops the conversion.
- **`picture_resolution`** is how many pixels a picture may have for each inch of its place, from 50 to 2400, or
  `original` for as many as its file has: [large pictures](overview.md#document-handling).
- **`upgrade_check`** is for front ends: `false` stops them from [looking for a newer version](../operations/releases.md#news-of-a-newer-version).
  It is the only key that also counts in the user's and the computer's config when another one applies.

## Jobs

A job converts a set of files. Any config may define some:

```yaml
jobs:
  handbook:
    files: [intro.md, "guide/**/*.md"]
    exclude: [guide/drafts]
    output: dist/handbook.zip
    mode: zip # the default, or files or combined
    options:
      pdf:
        paper: a5
```

| Setting                                     | Meaning                                                                                                                         |
| ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `files`                                     | What to convert, in this order, with the matches of each pattern in order of path. A file that comes twice counts once          |
| `exclude`                                   | What to leave out. A directory stands for everything in it                                                                      |
| `output`                                    | The archive, which ends in `.zip`, the directory, or the one file                                                               |
| `mode`                                      | `zip` puts the outputs in one archive; `files` writes them to a directory; `combined` [makes one document](#combined-documents) |
| `format`                                    | As `--format`; by default the extension of a combined `output`, or else PDF                                                     |
| `title`, `subtitle`, `author`               | Those of a combined document                                                                                                    |
| `image_root`                                | As `--image-root`                                                                                                               |
| `strict`                                    | As `--strict`                                                                                                                   |
| `date`, `lang`                              | For documents whose front matter has none                                                                                       |
| `design`                                    | Instead of the config's own                                                                                                     |
| `variables`                                 | [Values](#variables) that win over those of the config and of documents                                                         |
| `on_error`, `picture_resolution`, `options` | Instead of the config's own; `options` are those of each plugin, by its name                                                    |

- **Patterns:** within a name, `*` matches anything, `?` one character and `[a-z]` one of those. `**` matches any
  directories. Names that start with a dot need one in the pattern, and linked directories are not searched. One that
  matches no file, or only excluded ones, is an error. `[[]` stands for `[`.
- **Paths** start in the config file's directory, but in the current one for a user or global config, so that its jobs can
  be for any project. They may lead anywhere.
- **Outputs keep the inputs' directories**, below the one that holds the start of the paths and every input. Two inputs with the
  same output are an error, as is one that would be overwritten, and an output that an earlier job in the same run wrote. Outputs of earlier runs are not removed.
- **Links** from one document to another in the job lead to its output.
- **With a [fixed date](../product/overview.md), the same input gives the same archive**, in which every file has the same fixed time.
- **A document that fails** does not stop the others from being tried, but the job then writes nothing. If an
  output cannot be replaced, those before it are put back. Nor does a job that fails stop the next.
- **The files of a job are converted at the same time**, one for each processor that md-export may use, but at most 16, and fewer if they are long, as
  those need much memory. The results do not depend on it, and warnings and errors come in the order of the files.
- **Jobs run at the same time too**, sharing those processors, but write in the order of the config, which is also that of their messages. **A job can use what an
  earlier one wrote**, as a document, an image or an included file: if it had looked for that before it was written, it runs again. Only files that a plugin reads by itself are not noticed.
- Jobs need no [trust](#safety), as only plugins do.

`config check` checks the settings of jobs, but does not look for their files.

### Combined documents

`combined` makes one document of all of them, in order, after a list of contents. Each starts on a new page.

- **Titles:** the contents list each document's headings, so one that does not start with a level 1 heading, pictures aside, gets one: the
  `title` in its front matter, or else its file name.
- **Links** to another document in the job lead to its first heading, or to the heading or
  [place](overview.md#html-in-markdown) they name. One to a place that does not exist becomes plain text, with a warning.
- **Headings, places and footnotes** that have the same name in two documents stay apart.
- **`title`, `subtitle`, `author`, `date` and `lang`** of the whole come from the job alone, as the documents may disagree. The `subtitle` of a document is below its own title.
- A renderer that cannot do this [says so](plugins.md#manifest), and using it is a config error.

## Variables

```yaml
variables:
  product: Harbour
  version: 2.60
```

`{{product}}` in a document is then "Harbour". It is part of the core, as it also works where no plugin gets to.

- **Values come from**, the strongest first: `--set name=value`, the job, `variables` in the document's front matter, and the config.
- **They work** in the text, addresses, titles, descriptions and place names of a document, its `title`, `subtitle` and authors, and files that become part of it. Also in a job's `output`, `title`, `subtitle` and `author`, and what a [design](designs.md#around-the-document) puts around a document. A document's own values do not count for a job's settings, so that it cannot choose where it is written.
- **In a block of code** only with the word `variables` after the language, or in its place, which no plugin then sees. Never in code within text, or in formulas, where braces mean something else.
- **A value is only ever text**: it is put in after Markdown and HTML are read, and before any plugin runs. In an address it is encoded as its place there needs; one at the start may be an address itself. In a block of code it is as it is. Plugins that go by text, such as callouts, take it for text of the document.
- **Names** begin with a letter, and have only letters, digits, `_` and `-`. Any other `{{…}}`, and `${{…}}`, stays.
- **`\{{name}}`** is `{{name}}` itself, in Markdown and HTML. Code, front matter and a config have no such sign, as a path may end with `\`.
- **A name without a value** is an error. `on_error: warn` leaves it, with a warning, but not in a job's settings.
- **Without any variables**, `{{…}}` in a document has no meaning. In a job or design it always needs a value, which `config check` warns of for jobs.
- **An `output`** cannot have a value that is empty or has what no name of a file can have on every system, such as `/` or `:`, and no part of it can become `..`.
- **Numbers** in YAML stay as they are written. TOML does not keep that, so one with a point is an error there.
- **None come from the environment**, as a document could then show a secret.

## Plugins from Git

```yaml
plugins:
  plantuml:
    git: https://github.com/someone/md-export-plantuml
    ref: 4f2c9a1be07d3c58a6f1e2d490b7c8a35e6d1f02 # or a tag or branch
    path: plugin # optional: its directory there
```

- **`install` and `update`** do this for all that a config uses, [designs](designs.md#from-git) and [fonts](#fonts-from-google-fonts) included, and ask once. `plugins install` and `plugins update` are for
  plugins alone. `update` first says that md-export itself has `upgrade`, as `update` meant that before 2.0.
- **`plugins install` downloads what is missing**, for the config that applies. It lists each plugin with its commit and asks
  once; `--yes` does not ask. No other command does, a conversion included: it stops, and names `md-export install`.
- **The lock file** beside the config, `md-export.lock` for `md-export.yaml`, holds the commit of each `ref`, so that installing
  again gives the same. `plugins update` follows each `ref` anew. A lock file belongs in version control.
- **`ref`** is a commit in full, a tag or a branch. We recommend a commit, as the others can move. A name that is both a tag
  and a branch is an error, unless written as `refs/tags/…` or `refs/heads/…`.
- **A commit must be on a branch or tag** of the repository, as GitHub also serves those of forks at its address.
- **Only `https://` addresses**, redirects included. A private repository needs a token in `MD_EXPORT_TOKEN_github_com`, with the
  host's own name, in which `.` and `:` become `_`, and `-` becomes `__`. Only that host is given it.
- **`MD_EXPORT_CERTIFICATES`** names a PEM file of certificates to accept besides the computer's own.
- **Installed plugins** are in `$XDG_DATA_HOME/md-export-plugins`, by default in `~/.local/share`; on Windows,
  `%LOCALAPPDATA%\md-export\plugins`. Every config shares them, by repository and commit.
- **All of the repository is kept**, except links and submodules, which give a warning. Files in Git LFS stay pointers.
- **What the repository lacks**, such as compiled programs, its manifest can [download](plugins.md#downloads). Nothing in
  it is run or built to install it.

## Fonts from Google Fonts

`fonts` lists families by the names that Google Fonts has, capitals included. Every renderer gets
[where their files are](plugins.md#fonts), and its own options say which it uses.

- **`install` downloads what is missing**, as for plugins, and `fonts install` and `fonts update` are for fonts alone. Converting
  never does: a font that is not installed, or not as the lock file has it, is an error that names `md-export install`.
  `config check` accepts one that is not installed, as the config is right.
- **The styles are regular, bold, italic and bold italic.** For one that a family lacks, the closest it has is installed.
- **The lock file** also holds each font's files, by address and checksum. md-export 2.0 refuses a lock file that has fonts, as it
  would lose them, and any later version reads one without.
- **Installed fonts** are in `$XDG_DATA_HOME/md-export-fonts`; on Windows, `%LOCALAPPDATA%\md-export\fonts`. Every config shares
  them, by name and content. The licence is kept beside each.
- **Only three places are asked**, over HTTPS and without redirects: `fonts.googleapis.com` for the addresses, `fonts.gstatic.com` for the
  files and `raw.githubusercontent.com/google/fonts` for the licences. `MD_EXPORT_GOOGLE_FONTS` names one address to use instead of
  all three, for tests and mirrors; no config can. The lock file always has Google's addresses, so it works with either.
- **What they answer is not trusted.** Sizes are limited, addresses must be of those places, and each file must be a font of that
  family.

## Formats

The extension says which it is: `.yaml` or `.yml`, or else `.toml`. Both hold the same settings, under the same rules, so
`plugins.pdf.options.paper` above is this in TOML:

```toml
[plugins.pdf.options]
paper = "a4"
```

YAML is read strictly, so that a slip does not go unnoticed:

- An empty value is an error, as `lineColor: #ff0000` is empty: `#` starts a comment, so colours need quotes.
- Anchors, aliases, `<<`, custom tags, repeated keys and a second document are errors.
- `yes`, `no`, `0755` and `1_000` are text, not booleans or numbers.

In TOML, a date or time without quotes is an error.

## Default config

md-export ships a config that lists its own plugins, as any other config would. The user's goes on top of it, and can
change, disable or replace them. It is part of the installation, so an upgrade replaces it.

## Precedence

Command-line flags, then the config file, then the default config, then each plugin's manifest.

One config file applies: the first of these that exists. The rest are ignored, not merged, but for `upgrade_check: false`.

| Order | Config | Where                                                                                             |
| ----- | ------ | ------------------------------------------------------------------------------------------------- |
| 1     | Named  | `--config`, or else `MD_EXPORT_CONFIG`                                                            |
| 2     | Local  | The current directory                                                                             |
| 3     | User   | `$XDG_CONFIG_HOME/md-export`, by default `~/.config/md-export`; on Windows, `%APPDATA%\md-export` |
| 4     | Global | `/etc/md-export`; on Windows, `%ProgramFiles%\md-export`                                          |

- Only administrators can write to the global place, as its config can add programs that anyone on the computer then runs.
- A named config can have any name. The others are `md-export.yaml`, `md-export.yml` or `md-export.toml`, and more than one
  in the same place is an error.
- A named config that is missing, or any config that cannot be used, is an error, and the next is not tried.
- Only a named config may be something other than an ordinary file, such as a pipe.
- It may be up to 1 MB.

`config check` says which file applies, then shows each value and where it came from: the file, the design or a default. An
option that follows the design is a comment, so that the output can be used as a config and still follows it. All is in the
format of that file (YAML without one), once the enabled plugins have accepted their options. `convert` runs only the plugins
a document needs, so it does not notice a bad option of another.

## Safety

Trust the config, never the document.

- **Any config can add plugins**, which are programs that run with the user's permissions and without a sandbox.
- **A plugin from Git needs its owner trusted**, such as `github.com/someone`, whichever config names it: to be installed, and each
  time it is used. Its own directory needs no trust.
- **A local config needs trust to add or replace one**, even one that is not enabled: its directory must be on the user's list. Otherwise md-export
  stops before starting anything, and gives the command that adds it. A downloaded project therefore runs nothing until the user trusts it.
- **Named, user and global configs need no trust**, as the user or an administrator chose them. A relative path in
  `MD_EXPORT_CONFIG` does, as it leads to a different file in each project. Nor do the plugins that ship
  with md-export.
- **`config check` and `plugins check` start the enabled plugins too.** `plugins list` only reads their manifests. All
  three need a config without mistakes, and `list` needs no program to exist.
- **A document never runs code.** Neither its text nor its front matter can add, configure or change a plugin, or name a font to install.
- **Fonts need no trust**, whichever config names them, as they are data, from one known place, and installed only when asked. A broken
  or hostile one is an error, in the program that reads it.
- **Designs need no trust**, from Git or elsewhere, as they are data: colours, sizes, names of fonts and a picture, all checked. One from Git can read
  only files of its repository, and one in a folder only its own logo, though it can extend another anywhere. `install` asks the server of a design's address for the commit before it asks the user.
- **Nor can a document or config start or change an [upgrade](../operations/releases.md#upgrades)**, which runs a downloaded program.

`version` works as the plugin contract's does: a breaking change raises it.

### Trusted places

`md-export trust add <place>` trusts a directory or an owner of Git repositories, `trust list` shows them all and
`trust remove <place>` stops trusting one.

- **An owner** is a host and what follows it, such as `github.com/someone`, and covers all that is under it. A single repository
  works too. `github.com/jdc-projects` is there from the start, and can be removed.
- The address in the config decides the owner, never anything in the repository, even if the host redirects to another.
- **Of a directory**, only itself is trusted, not those inside it. Its real path counts, without links.
- It stays trusted when its config or plugins change, and so does anything put at that path later.
- The list is `trust.json`, in the directory of the user config. No config can change it.
