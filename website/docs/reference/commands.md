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
  plugins  Shows the plugins, and tries them out
  trust    Says which projects may bring plugins, which are programs, in their own config
  update   Updates a copy that the install script installed, over the network
  help     Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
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
      --image-root <DIRECTORY>   Directory that images may come from; the document's own by default
      --strict                   Fail if there is any warning
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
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
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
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
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export plugins

```text
Shows the plugins, and tries them out

Usage: md-export plugins [OPTIONS] <COMMAND>

Commands:
  list   Lists every plugin, without starting any
  check  Starts each enabled plugin, and converts its sample if it has one
  help   Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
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
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust

```text
Says which projects may bring plugins, which are programs, in their own config

Usage: md-export trust [OPTIONS] <COMMAND>

Commands:
  add     Lets the config in a directory, but not in those inside it, add plugins
  list    Shows each trusted directory
  remove  Stops trusting a directory
  help    Print this message or the help of the given subcommand(s)

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust add

```text
Lets the config in a directory, but not in those inside it, add plugins

Usage: md-export trust add [OPTIONS] <DIRECTORY>

Arguments:
  <DIRECTORY>

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust list

```text
Shows each trusted directory

Usage: md-export trust list [OPTIONS]

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export trust remove

```text
Stops trusting a directory

Usage: md-export trust remove [OPTIONS] <DIRECTORY>

Arguments:
  <DIRECTORY>

Options:
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```

## md-export update

```text
Updates a copy that the install script installed, over the network

Usage: md-export update [OPTIONS]

Options:
      --check                    Only say whether there is a newer version, whatever installed this one
      --config <FILE>            Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or `.toml` in the current directory, the user's config directory or the computer's
  -v, --verbose...               Show how long each stage takes; twice for more detail
      --log-format <LOG_FORMAT>  How to write warnings, errors and logs [default: text] [possible values: text, json]
  -h, --help                     Print help
```
