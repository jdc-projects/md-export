---
search_title: Variables in Markdown documents
description: Put a name, a version or a customer in one place, and use it in many documents, titles and file names.
---

# Variables

For what stands in many places, such as the name of a product or its version. Set it once in the [config](config.md), and write `{{name}}` where it should be:

```yaml title="md-export.yaml"
version: 1
variables:
  product: Harbour
  version: 2.6
```

````md title="install.md"
# Install {{product}} {{version}}

Download it from [our site](https://example.com/{{version}}/), and run:

```bash variables
./install.sh --version {{version}}
```
````

## One document for each customer

A [job](jobs.md) can have values of its own, and use them in its `output`, `title`, `subtitle` and `author`:

```yaml title="offers.yaml"
version: 1
jobs:
  acme:
    files: [offer.md]
    mode: combined
    output: out/{{customer}}.pdf
    title: An offer for {{customer}}
    variables: { customer: Acme }
  globex:
    files: [offer.md]
    mode: combined
    output: out/{{customer}}.pdf
    title: An offer for {{customer}}
    variables: { customer: Globex }
```

## The version from CI

`--set` gives a value on the command line, as often as you need:

```bash
md-export --set version="$(git describe --tags)"
md-export convert install.md --set version=2.7 --set product=Harbour
```

## Where values come from

If several places have the same name, the first of these wins:

1. `--set` on the command line
2. `variables` of the job
3. `variables` in the document's [front matter](front-matter.md)
4. `variables` in the config

A name begins with a letter, and has only letters, digits, `_` and `-`. A value is text, a number, or `true` or `false`. Put a value that begins with `{{` in quotes, as YAML gives braces a meaning of their own. In TOML, put numbers in quotes too, as `2.60` would become `2.6`.

## Where they work

- **In a document**, in all text, links and pictures, HTML included but for the sizes of pictures, and in the `title`, `subtitle` and `author` or `authors` of its front matter. Files that it [includes](plugins/includes.md) have its values too.
- **In code and diagrams**, only if the word `variables` is after the language, as in the first example, since code often has `{{…}}` of its own. Never in code within a sentence, or in formulas.
- **In a job's** `output`, `title`, `subtitle` and `author`, and in the header, footer and `above_title` of a [design](designs.md). A document's own values do not count for a job's settings.

Good to know:

- **A value is only ever text.** `*`, `<b>` or `|` in it show as they are. In a link, it is encoded as addresses need, and the braces can have no spaces in them.
- **A name without a value stops the conversion**, so that no customer ever reads `Dear {{customer}}`. In a document or a design, `on_error: warn` only warns.
- **To write `{{name}}` itself**, put a `\` before it: `\{{name}}`. In code this does not work, so leave out the word `variables` there. Anything else in braces stays, such as `{{ a.b }}` and `${{ name }}`.
- **If nothing has any variables**, `{{…}}` in a document has no meaning, and stays as it is.
