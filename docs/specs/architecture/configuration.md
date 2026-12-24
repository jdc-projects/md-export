# Configuration

One TOML file covers styling, behaviour and plugins. Everything has a default, so none is needed.

```toml
version = 1
on_error = "fail"                     # or "warn": keep the original code block

[pdf]
paper = "a4"
margin = "20mm"
font = "Libertinus Serif"
font_size = "11pt"
page_numbers = true
code_theme = "light"

[mermaid]
enabled = true
theme = "default"

[[plugins]]
path = "./plugins/plantuml"
options = { theme = "plain" }
timeout = "60s"
```

Transforms run built-in first, then in the order of `[[plugins]]`. An unknown key is an error.

## Precedence

Command-line flags, then the config file, then defaults. Exactly one config file applies: the one
named by `--config` or `MD_EXPORT_CONFIG`, otherwise `md-export.toml` in the current directory.

## Trust

External plugins run with the user's permissions, so a conversion inside a downloaded repository must
not start one unnoticed.

| Config found through              | Styling and built-ins | External plugins                      |
| --------------------------------- | --------------------- | ------------------------------------- |
| `--config` or `MD_EXPORT_CONFIG`  | Yes                   | Yes                                   |
| `md-export.toml` in the directory | Yes                   | No: stops, and says to use `--config` |
| Front matter                      | No                    | No                                    |

`version` follows the same rule as the plugin contract: a breaking change raises it.
