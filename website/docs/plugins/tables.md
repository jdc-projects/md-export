---
search_title: Markdown tables from CSV and JSON
description: Make tables in Markdown from the data in CSV, TSV and JSON files.
---

# Tables

Makes tables of data in CSV and JSON files. It is off until you turn it on:

```yaml title="md-export.yaml"
version: 1
plugins:
  tables:
    enabled: true
```

With this file, a `table` block here is replaced by a table of it:

```csv title="prices.csv"
name,price,stock
Tea,£2.50,40
"Cake, large",£13.00,2
```

````md title="report.md"
```table
file: prices.csv
```

```table
file: prices.csv
columns:
  - price: Price each
  - name
```
````

| Setting     | Meaning                                                                                                |
| ----------- | ------------------------------------------------------------------------------------------------------ |
| `file`      | A `.csv`, `.tsv` or `.json` file, relative to the one that names it, with `/` between folders          |
| `columns`   | Which columns to show, in this order, by default all. `name: Heading` gives one another heading        |
| `separator` | What is between the cells of a CSV file, such as `";"`. By default a comma, and for `.tsv` files a tab |

- **Files must be UTF-8.** In Excel, save as "CSV UTF-8".
- **CSV:** the first row holds the names. Every row needs as many cells, and one that holds a separator, quote or new line must
  be in double quotes. The same goes for `.tsv` files.
- **Separators:** write them in quotes, such as `";"`, `"|"` or `"\t"` for a tab. A first line such as `sep=;`, which Excel
  knows, works too.
- **JSON:** a list of records, such as `[{ "name": "Tea" }, { "name": "Cake" }]`. A cell is empty if its record lacks that name.
- **Numbers** are to the right if the whole column is numbers, percentages, or amounts with a sign or code, such as `£5` or
  `5 EUR`.
- **Cells are plain text**, so Markdown in them is shown as it is. Spaces around it are left out.
- **At most 100 columns** fit in a table. Choose some of a wider file with `columns`.
- **Values are plain text**, as in the config. Put one that holds ` #` or `: ` in quotes.
- **Files must be inside the [image root](../safety.md)**, as images must, and on your computer.
- **A mistake stops the conversion**, unless the config has `on_error: warn`. For a CSV file, the message names the line in it.
