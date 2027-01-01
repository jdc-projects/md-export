---
search_title: Markdown to PDF with Mermaid diagrams
description: Convert a Markdown file with Mermaid diagrams to a PDF with one command, without a browser, Node or LaTeX to install.
---

# Markdown to PDF with Mermaid diagrams

md-export draws the diagrams itself, so there is no browser, Node or LaTeX to install, and your document stays on your computer. You only need [md-export](../install.md).

Save this as `orders.md`:

````md title="orders.md"
# How an order gets to you

Three systems take part, from the web shop to the van.

```mermaid
flowchart LR
  Shop[Web shop] --> Pay{Paid?}
  Pay -- yes --> Store[Warehouse]
  Pay -- no --> Mail[Email to the customer]
  Store --> Van[Delivery]
```

The warehouse only learns of an order once it is paid:

```mermaid
sequenceDiagram
  Shop->>Bank: Charge 24.50
  Bank-->>Shop: Paid
  Shop->>Warehouse: Pack order 1042
  Warehouse-->>Shop: Packed
```

| Step     | Usually takes |
| -------- | ------------- |
| Payment  | 2 seconds     |
| Packing  | 3 hours       |
| Delivery | 1 day         |
````

Then run:

```bash
md-export convert orders.md
```

This writes `orders.pdf` beside it:

![A page with a heading, a flowchart, a sequence diagram and a table](images/pdf-with-mermaid.png)

The diagrams are drawn, not photographed: they stay sharp at any size, and their words can be searched and copied.

## Other colours

A [design](../designs.md) changes the document and its diagrams together:

```bash
md-export convert orders.md --design modern
```

## If a diagram has a mistake

The conversion stops, and says in which line of your file it is. You never get a PDF with a diagram missing, unless you ask for that with [`on_error: warn`](../plugins/mermaid.md).

## More

- [Every type of diagram, and its settings](../plugins/mermaid.md)
- [Diagrams from `.mmd` files](../plugins/includes.md#diagrams-and-charts)
- [Paper, margins, fonts and page numbers](../plugins/pdf.md)
- [Bar, line and other charts from data](../plugins/charts.md)
