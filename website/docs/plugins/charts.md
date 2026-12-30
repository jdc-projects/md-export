---
search_title: Vega-Lite charts in Markdown
description: Draw charts in Markdown with Vega-Lite, from data in the document or in CSV and JSON files.
---

# Charts

Draws charts in the notation of [Vega-Lite](https://vega.github.io/vega-lite/). It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  charts:
    enabled: true
```

With this file, each `vega-lite` block here is replaced by its chart:

```csv title="visits.csv"
month,visits
2026-01,120
2026-02,180
2026-03,150
```

````md title="report.md"
```vega-lite
{
  "description": "Visits grew in February, then fell a little",
  "data": { "url": "visits.csv" },
  "mark": "line",
  "encoding": {
    "x": { "field": "month", "type": "temporal" },
    "y": { "field": "visits", "type": "quantitative" }
  }
}
```

```vega-lite
{
  "data": { "values": [{ "drink": "Tea", "sold": 28 }, { "drink": "Coffee", "sold": 55 }] },
  "mark": "bar",
  "encoding": {
    "x": { "field": "sold", "type": "quantitative" },
    "y": { "field": "drink" }
  }
}
```
````

A chart can also be [in a file of its own](includes.md#diagrams-and-charts), such as `visits.vl.json`.

Vega-Lite has [many examples](https://vega.github.io/vega-lite/examples/) to start from.

- **Data** can be in the chart (`values`), or in a file (`url`), relative to the document or included file that names it. Files
  must be inside the [image root](../safety.md), as images must. Nothing is fetched from the web, so download what an example
  uses first.
- **With a [design](../designs.md)**, charts have its colours. What the chart or the option `config` sets wins, such as `"config": { "mark": { "color": "teal" } }` in a chart. Your own list of colours for several series
  goes in the design's `charts`.
- **`description`** is what screen readers read. Without it, they read the title or the labels.
- **Charts do not react**, as a PDF cannot, so tooltips, selections and links do nothing.
- **Images** in charts are not supported.
- **A chart can have** up to 100,000 marks, and be 10,000 pixels wide or high. For more data, use `aggregate` or `bin`.
- **Times** without a zone are in UTC, and `now()` is the document's `date`, if it has one.
- **A mistake stops the conversion**, unless the config has `on_error: warn`. Vega-Lite says nothing about some mistakes, such as
  a field that the data lacks, so look at the result.

| Option   | Default | Meaning                                                                                                                       |
| -------- | ------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `config` | `{}`    | [Vega-Lite's configuration](https://vega.github.io/vega-lite/docs/config.html) for every chart, such as its colours and fonts |
