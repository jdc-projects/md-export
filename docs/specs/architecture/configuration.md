# Configuration

One YAML or TOML file covers styling, behaviour and plugins. Everything built in has a default, so none is needed.

```yaml
version: 1
on_error: fail # or warn
transforms: [plantuml, mermaid] # optional: the order to run them in

plugins:
  pdf:
    options:
      paper: a4
      margin: 20mm
  mermaid:
    options:
      theme: neutral
  plantuml:
    path: ./plugins/plantuml # external plugins only
    enabled: true # the default, unless the manifest says otherwise
    timeout: 60s # the default; applies to transforms and external renderers
    options:
      theme: plain
```

Every plugin, built in or external, is configured the same way. Relative paths resolve against the config
file's directory. An unknown key is an error, and `version` is required.

- **Names:** the key must equal the name in the plugin's manifest. `path` is required for external plugins
  and an error on built-in names, which are reserved.
- **Options** belong to the plugin. The core merges the user's over the
  [plugin's defaults](plugins.md#defaults) without knowing what any of them mean.
- **Order:** built-in transforms that include other Markdown files run first, then external ones, by name,
  then the other built-in ones, by name. What an include brings in is therefore transformed too, and a
  plugin can produce Mermaid for the built-in transform to draw. `transforms` replaces that order, and must name each enabled transform
  once and nothing else.
- **`timeout`** is a time such as `"90s"` or `"5m"`, up to 24 hours. The PDF renderer has none.
- **`on_error`** covers errors a transform reports for a node: `warn` keeps that node unchanged. A
  plugin that itself fails, or a renderer error, always stops the conversion.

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

## Precedence

Command-line flags, then the config file, then plugin and core defaults. `config check` shows each value
and where it came from, in the format of the file (YAML without one), once the built-in plugins have accepted their options. `convert` runs only the transforms a document needs, so
it does not notice a bad option of another. Exactly one config file applies: the one
named by `--config` or `MD_EXPORT_CONFIG`, otherwise `md-export.yaml`, `md-export.yml` or `md-export.toml` in the
current directory, where having more than one is an error. It may be up to 1 MB.

## Trust

External plugins run with the user's permissions, so a conversion inside a downloaded repository must
not start one unnoticed.

| Config found through             | Styling and built-ins | External plugins                      |
| -------------------------------- | --------------------- | ------------------------------------- |
| `--config` or `MD_EXPORT_CONFIG` | Yes                   | Yes                                   |
| Being in the current directory   | Yes                   | No: stops, and says to use `--config` |
| Front matter                     | No                    | No                                    |

Any `path` counts as an external plugin, even a disabled one. A found config must be an ordinary
file, not a device or pipe. Raising `timeout` above its default is an
error in a config that may not run external plugins. `plugins check` follows the same rules. `version` works as the plugin contract's does: a breaking change
raises it.
