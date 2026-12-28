---
search_title: LaTeX formulas in Markdown
description: Draw LaTeX formulas in Markdown with MathJax, and define macros for them.
---

# Maths

Draws formulas in LaTeX's notation, with [MathJax](https://www.mathjax.org). It is off until you turn it on, as `$` is then no
longer ordinary text:

```yaml title="md-export.yaml"
version: 1
plugins:
  maths:
    enabled: true
    options:
      macros:
        RR: \mathbb{R}
        half: ["\\tfrac{#1}{2}", 1]
```

```md title="maths.md"
Einstein's $E = mc^2$ is in a line of text. This is on its own:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

With the macros above, $\half{x} \in \RR$. Tea costs \$5.
```

- **`$…$`** is a formula in a line, and **`$$…$$`**, on lines of its own, one that is larger and in the middle.
- **For a dollar sign**, write `\$`. Otherwise, `$5 to $10` holds a formula.
- **What works** is what MathJax has for LaTeX and AMS-LaTeX, and colours, chemistry (`\ce{H2O}`) and more. Links and HTML
  do not.
- **`\tag`, `\label` and `\eqref`** work, for labels above the place that refers to them. A label needs a `\tag`, as equations
  are not numbered by themselves. So does `\def`, for the rest of the
  document.
- **New lines (`\\`) and `\tag`** need a formula of its own.
- **A formula that is too wide** shrinks to fit.
- **The PDF's bookmarks** leave out formulas in headings, as they can only hold text.
- **A mistake stops the conversion**, unless the config has `on_error: warn`.
- **Hebrew and Arabic** in a formula come out from left to right, with a warning.
- **A screen reader** reads the formula's source.

| Option   | Default | Meaning                                                                                                                                              |
| -------- | ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `macros` | `{}`    | Commands of your own, by name. Each is what it stands for, or a list of that, how many arguments it takes and, optionally, the default for the first |
