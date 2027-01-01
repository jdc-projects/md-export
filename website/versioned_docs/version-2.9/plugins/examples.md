---
description: Two complete plugins to copy, one for cards beside each other and one for an entry of an API reference.
---

# Example plugins

Two complete plugins built from [parts](contract.md#parts). Neither has anything for one format alone: each works in PDF, PNG, HTML and Word. Copy one, and change it to
suit your documents. [Writing a plugin](writing.md) explains the manifest and how a plugin runs.

## Cards

![Three cards beside each other, each with a large figure, a label and some text](images/cards.png)

The document lists the cards in YAML:

````md title="cards.md"
```cards
- figure: 42%
  label: Growth
  text: More than any year before.
- figure: 1,204
  label: Customers
  text: In 31 countries.
- figure: "9.8"
  label: Score
  text: Out of ten.
```
````

The plugin makes a box of each, and puts three in a row:

```yaml title="plugins/cards/md-export-plugin.yaml"
contract: 1
name: cards
kind: transform
reuse: true
runtime: bun
main: plugin.js
sample: sample.md
match:
  - type: code
    lang: cards
```

```js title="plugins/cards/plugin.js"
import { createInterface } from "node:readline";

const teal = { light: "#0f766e", dark: "#5eead4" };

const text = (value, look) => ({ type: "text", value: String(value), data: { look } });
const paragraph = (...children) => ({ type: "paragraph", children });
const box = (data, children) => ({ type: "containerDirective", name: "card", data, children });

/** The text of a setting, so that a mistake is an error and not "undefined" in the document. */
const read = (settings, name) => {
  const value = settings?.[name] ?? "";
  if (value === "" || typeof value === "object") throw new Error(`needs a text for ${name}`);
  return String(value);
};

const card = (settings) =>
  box({ look: { border: "line" } }, [
    paragraph(text(read(settings, "figure"), { size: 2.5, colour: teal })),
    paragraph(text(read(settings, "label"), { size: 0.85, colour: "quiet" })),
    paragraph(text(read(settings, "text"))),
  ]);

for await (const line of createInterface({ input: process.stdin })) {
  const { nodes } = JSON.parse(line);
  const replacements = [];
  const errors = [];
  for (const { id, node } of nodes) {
    try {
      const cards = Bun.YAML.parse(node.value);
      if (!Array.isArray(cards) || !cards.length) throw new Error("needs a list of cards");
      replacements.push({ id, nodes: [box({ columns: [1, 1, 1] }, cards.map(card))] });
    } catch (error) {
      errors.push({ id, message: error.message });
    }
  }
  console.log(JSON.stringify({ contract: 1, replacements, errors }));
}
```

````md title="plugins/cards/sample.md"
```cards
- figure: 1
  label: Card
  text: Only one.
```
````

- **Quotes** around `"9.8"` keep a number as it is written. Without them, `1.50` would be `1.5`.
- **A row that is not full** leaves the rest of its columns empty.
- **On a narrow screen**, HTML puts the cards below each other.

## An API entry

![An entry with the method in a badge, the address, a table of parameters and an answer](images/endpoint.png)

````md title="api.md"
```endpoint
method: GET
path: /users/{id}
about: Gives one user.
parameters:
  id: The number of the user.
  fields: Which fields to give. All, if left out.
answer: |
  { "id": 7, "name": "Ada" }
```
````

The method is a badge, and everything stays on one page:

```yaml title="plugins/endpoint/md-export-plugin.yaml"
contract: 1
name: endpoint
kind: transform
reuse: true
runtime: bun
main: plugin.js
sample: sample.md
match:
  - type: code
    lang: endpoint
```

```js title="plugins/endpoint/plugin.js"
import { createInterface } from "node:readline";

const colours = {
  GET: "#0f766e",
  POST: "#1d4ed8",
  PUT: "#92400e",
  PATCH: "#6d28d9",
  DELETE: "#b91c1c",
};

const text = (value, look) => ({ type: "text", value: String(value), data: { look } });
const code = (value) => ({ type: "inlineCode", value });
const paragraph = (...children) => ({ type: "paragraph", children });
const row = (...cells) => ({
  type: "tableRow",
  children: cells.map((cell) => ({ type: "tableCell", children: [cell] })),
});

/** The text of a setting, so that a mistake is an error and not "undefined" in the document. */
const read = (settings, name) => {
  const value = settings?.[name] ?? "";
  if (value === "" || typeof value === "object") throw new Error(`needs a text for ${name}`);
  return String(value);
};

const endpoint = (settings) => {
  const method = read(settings, "method").toUpperCase();
  const [path, about] = ["path", "about"].map((name) => read(settings, name));
  const parameters = settings.parameters ?? {};
  if (typeof parameters !== "object" || Array.isArray(parameters))
    throw new Error("needs a line such as `id: What it means` for each of the parameters");
  const badge = text(method, { fill: colours[method] ?? "#57606a", colour: "#ffffff" });
  const rows = Object.keys(parameters).map((name) => row(code(name), text(read(parameters, name))));
  const children = [paragraph(badge, text(" "), code(path)), paragraph(text(about))];
  if (rows.length) {
    const header = row(text("Parameter"), text("Meaning"));
    children.push({ type: "table", align: [null, null], children: [header, ...rows] });
  }
  if (settings.answer !== undefined)
    children.push({ type: "code", lang: "json", value: read(settings, "answer").trimEnd() });
  const data = {
    group: true,
    look: {
      accent: colours[method] ?? "quiet",
      fill: { light: "#ffffff", dark: "#0d1117" },
      border: "line",
    },
  };
  return { type: "containerDirective", name: "endpoint", data, children };
};

for await (const line of createInterface({ input: process.stdin })) {
  const { nodes } = JSON.parse(line);
  const replacements = [];
  const errors = [];
  for (const { id, node } of nodes) {
    try {
      replacements.push({ id, nodes: [endpoint(Bun.YAML.parse(node.value))] });
    } catch (error) {
      errors.push({ id, message: error.message });
    }
  }
  console.log(JSON.stringify({ contract: 1, replacements, errors }));
}
```

````md title="plugins/endpoint/sample.md"
```endpoint
method: POST
path: /users
about: Adds a user.
```
````

## Try them

```yaml title="md-export.yaml"
version: 1
plugins:
  cards:
    path: ./plugins/cards
  endpoint:
    path: ./plugins/endpoint
```

```bash
md-export trust add .
md-export convert cards.md -o cards.pdf
md-export convert api.md -o api.html
```
