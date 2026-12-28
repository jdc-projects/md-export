---
search_title: GitHub callouts in Markdown
description: Draw GitHub's callouts, such as notes and warnings, as coloured boxes, and set their titles.
---

# Callouts

Draws [GitHub's callouts](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#alerts)
as boxes. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  callouts:
    enabled: true
```

```md title="callouts.md"
> [!NOTE]
> Worth knowing, even when skimming.

> [!WARNING]
> Needs attention at once.
```

The types are `NOTE`, `TIP`, `IMPORTANT`, `WARNING` and `CAUTION`, each in its own colour. The first line must hold nothing
else. A callout can hold anything that a quote can. It can also be inside a list, a quote or another callout, where GitHub shows
a quote instead.

An unknown type stays a quote, with a warning, as it is most likely a slip.

| Option             | Default     | Meaning                                                                      |
| ------------------ | ----------- | ---------------------------------------------------------------------------- |
| `titles.note`      | `Note`      | The heading of each, such as in another language. An empty one leaves it out |
| `titles.tip`       | `Tip`       |                                                                              |
| `titles.important` | `Important` |                                                                              |
| `titles.warning`   | `Warning`   |                                                                              |
| `titles.caution`   | `Caution`   |                                                                              |
