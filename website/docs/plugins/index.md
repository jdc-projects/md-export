# Plugins

Everything md-export does to a document, or writes, is done by a plugin. There are two kinds:

| Kind          | Does                                                             | Comes with md-export                                                                                                                                             |
| ------------- | ---------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Transform** | Changes parts of a document, such as code blocks in one language | [Mermaid](mermaid.md) and, turned off at first, [callouts](callouts.md), [charts](charts.md), [includes](includes.md), [maths](maths.md) and [tables](tables.md) |
| **Renderer**  | Writes the finished document in a format                         | [PDF](pdf.md)                                                                                                                                                    |

```bash
md-export plugins list    # what there is, and what is enabled
md-export plugins check   # starts each, and converts its sample
```

## Add one

A plugin is a folder. Give its `path` in the [config](../config.md):

```yaml
version: 1
plugins:
  shout:
    path: ./plugins/shout
    options:
      ending: "!!"
```

The name must be the one in the plugin's own manifest. Plugins are programs with the same access to your files as you, so
[look at one before you use it](../safety.md).

To make your own, see [writing a plugin](writing.md).
