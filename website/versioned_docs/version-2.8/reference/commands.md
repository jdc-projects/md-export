---
description: Every command and option of md-export, as its own help describes them.
---

# Command reference

What `--help` says for each command. [How to use them](../command-line.md) has examples.

## md-export

```text
Converts Markdown to other formats

Usage: md-export [OPTIONS] [COMMAND]

Commands:
  convert  Converts one document
  run      Runs one of the config's jobs, each of which converts several documents
  config   Works with the config file
  plugins  Shows, tries out and installs plugins
  designs  Shows, makes and tries out designs, which say how documents look
  fonts    Installs the fonts that the config names from Google Fonts
  trust    Says which projects and owners of Git repositories may bring plugins, which are programs
  install  Installs what the config uses, as the lock file beside it says: plugins and designs from Git repositories, and fonts from Google Fonts
  update   Updates what the config uses, and the lock file beside it. For md-export itself, use `upgrade`
  upgrade  Upgrades md-export itself, over the network, if the install script installed it
  docs     Opens the documentation of this version in the browser, without a network
  help     Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --set <NAME=VALUE>         The value of a variable, which wins over any other; can be given more than once
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
  -V, --version                  Print version

Without a command, runs every job in the config.
```

## md-export convert

```text
Converts one document

Usage: md-export convert [OPTIONS] <INPUT>

Arguments:
  <INPUT>  Markdown file, or `-` for stdin

Options:
  -o, --output <OUTPUT>          Where to write, or `-` for stdout; beside the input by default
      --format <FORMAT>          Output format; by default from the output's extension
      --design <NAME>            How it looks: the name of a design, or the directory of one. Replaces that in the config
      --set <NAME=VALUE>         The value of a variable, which wins over any other; can be given more than once
      --image-root <DIRECTORY>   Directory that images may come from; the document's own by default
      --strict                   Fail if there is any warning
      --watch                    Convert again whenever the document, or anything that it uses, changes, until Ctrl-C
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export run

```text
Runs one of the config's jobs, each of which converts several documents

Usage: md-export run [OPTIONS] <JOB>

Arguments:
  <JOB>  Its name in the config

Options:
      --design <NAME>            How it looks: the name of a design, or the directory of one. Replaces those in the config
      --watch                    Run again whenever its documents, or anything that they use, change, until Ctrl-C
      --set <NAME=VALUE>         The value of a variable, which wins over any other; can be given more than once
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export config

```text
Works with the config file

Usage: md-export config [OPTIONS] <COMMAND>

Commands:
  check  Checks the config, and shows each value and where it came from
  help   Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export config check

```text
Checks the config, and shows each value and where it came from

Usage: md-export config check [OPTIONS]

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export plugins

```text
Shows, tries out and installs plugins

Usage: md-export plugins [OPTIONS] <COMMAND>

Commands:
  list     Lists every plugin, without starting any
  check    Starts each enabled plugin, and converts its sample if it has one
  install  Downloads the plugins that the config takes from Git repositories, as they are in the lock file beside it
  update   Downloads what each tag and branch in the config leads to now, and changes the lock file
  help     Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export plugins list

```text
Lists every plugin, without starting any

Usage: md-export plugins list [OPTIONS]

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export plugins check

```text
Starts each enabled plugin, and converts its sample if it has one

Usage: md-export plugins check [OPTIONS]

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export plugins install

```text
Downloads the plugins that the config takes from Git repositories, as they are in the lock file beside it

Usage: md-export plugins install [OPTIONS]

Options:
      --yes                      Do not ask first
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export plugins update

```text
Downloads what each tag and branch in the config leads to now, and changes the lock file

Usage: md-export plugins update [OPTIONS]

Options:
      --yes                      Do not ask first
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export designs

```text
Shows, makes and tries out designs, which say how documents look

Usage: md-export designs [OPTIONS] <COMMAND>

Commands:
  list     Lists every design with a name, where it is, and what can be changed in it
  new      Makes a design of your own to change, which starts as another looks
  preview  Converts a sample document, to see what a design looks like
  check    Says what is wrong with a design, if anything
  help     Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export designs list

```text
Lists every design with a name, where it is, and what can be changed in it

Usage: md-export designs list [OPTIONS]

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export designs new

```text
Makes a design of your own to change, which starts as another looks

Usage: md-export designs new [OPTIONS] <NAME>

Arguments:
  <NAME>  What it is called, for one to use everywhere, or where to put it, such as ./acme

Options:
      --from <NAME>              The design it starts from [default: plain]
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export designs preview

```text
Converts a sample document, to see what a design looks like

Usage: md-export designs preview [OPTIONS] <NAME>

Arguments:
  <NAME>  Its name, or its directory

Options:
  -o, --output <OUTPUT>          Where to write; by default NAME-preview.pdf, or so, in the current directory
      --format <FORMAT>          Output format; by default from the output's extension, or else PDF
      --set <OPTION=VALUE>       Something to change in it, such as `primary=#0f4c5c`. Can be given more than once
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export designs check

```text
Says what is wrong with a design, if anything

Usage: md-export designs check [OPTIONS] <NAME>

Arguments:
  <NAME>  Its name, or its directory

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export fonts

```text
Installs the fonts that the config names from Google Fonts

Usage: md-export fonts [OPTIONS] <COMMAND>

Commands:
  install  Downloads the fonts that the config and its designs name from Google Fonts, as they are in the lock file beside it
  update   Downloads the newest version of each font that the config and its designs name, and changes the lock file
  help     Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export fonts install

```text
Downloads the fonts that the config and its designs name from Google Fonts, as they are in the lock file beside it

Usage: md-export fonts install [OPTIONS]

Options:
      --yes                      Do not ask first
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export fonts update

```text
Downloads the newest version of each font that the config and its designs name, and changes the lock file

Usage: md-export fonts update [OPTIONS]

Options:
      --yes                      Do not ask first
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust

```text
Says which projects and owners of Git repositories may bring plugins, which are programs

Usage: md-export trust [OPTIONS] <COMMAND>

Commands:
  add     Lets the config in a directory, but not in those inside it, add plugins; or any config, from an owner of repositories
  list    Shows each trusted directory and owner
  remove  Stops trusting a directory or owner
  help    Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust add

```text
Lets the config in a directory, but not in those inside it, add plugins; or any config, from an owner of repositories

Usage: md-export trust add [OPTIONS] <PLACE>

Arguments:
  <PLACE>  A directory, or an owner such as `github.com/someone`

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust list

```text
Shows each trusted directory and owner

Usage: md-export trust list [OPTIONS]

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust remove

```text
Stops trusting a directory or owner

Usage: md-export trust remove [OPTIONS] <PLACE>

Arguments:
  <PLACE>  A directory, or an owner such as `github.com/someone`

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export install

```text
Installs what the config uses, as the lock file beside it says: plugins and designs from Git repositories, and fonts from Google Fonts

Usage: md-export install [OPTIONS]

Options:
      --yes                      Do not ask first
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export update

```text
Updates what the config uses, and the lock file beside it. For md-export itself, use `upgrade`

Usage: md-export update [OPTIONS]

Options:
      --yes                      Do not ask first
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export upgrade

```text
Upgrades md-export itself, over the network, if the install script installed it

Usage: md-export upgrade [OPTIONS]

Options:
      --check                    Only say whether there is a newer version, whatever installed this one
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export docs

```text
Opens the documentation of this version in the browser, without a network

Usage: md-export docs [OPTIONS]

Options:
      --path                     Only print where the page is
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
  -q, --quiet                    Show only warnings and errors: neither progress nor what was converted
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```
