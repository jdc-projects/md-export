---
description: Write a plugin for md-export in any language, with a working example of a manifest and a program.
---

# Writing a plugin

A plugin is a folder with a manifest and a program. md-export starts the program, sends it a JSON request on standard
input for each document, and reads a JSON response to each from standard output. Any language will do.

This one turns code blocks marked `shout` into bold capitals.

## The manifest

It says what the plugin is, which parts of a document it wants, and its options with their defaults:

```yaml title="plugins/shout/md-export-plugin.yaml"
contract: 1
name: shout
kind: transform
reuse: true
runtime: bun
main: plugin.js
sample: sample.md
match:
  - type: code
    lang: shout
defaults:
  ending: "!"
```

`runtime: bun` runs JavaScript or TypeScript in the [Bun](https://bun.sh) that comes with md-export, so nobody has to install
anything. For another language, use [`command`](contract.md#the-manifest) instead.

## The program

```js title="plugins/shout/plugin.js"
import { createInterface } from "node:readline";

for await (const line of createInterface({ input: process.stdin })) {
  const { nodes, options } = JSON.parse(line);
  const replacements = nodes.map(({ id, node }) => {
    const text = { type: "text", value: node.value.toUpperCase() + options.ending };
    const bold = { type: "strong", children: [text] };
    return { id, nodes: [{ type: "paragraph", children: [bold] }] };
  });
  console.log(JSON.stringify({ contract: 1, replacements }));
}
```

The nodes are [mdast](https://github.com/syntax-tree/mdast), a common way to describe Markdown.

## One program for many documents

Starting a program often takes longer than what it does for a document. So with `reuse: true` in the manifest, md-export starts yours once, or a few times to
use more of the processor, and gives it one document after another. For hundreds of documents, that can be many times faster. Every plugin should have it, unless it can't work that way.

- **Each request is a line, and so is each answer.** Read lines until the input ends, as above, and write each answer at once, without line breaks in it. In Python, that is
  `for line in sys.stdin.buffer:` and `print(json.dumps(answer), flush=True)`.
- **Keep nothing from one document that could change the next**, such as a list that you add to. Make those inside the loop. What is the same for all can stay outside it, such as a library that you load.

[The contract](contract.md#several-documents) has the details. Versions before 2.9 refuse a plugin with `reuse`, so say in your README that it needs 2.9 or later.

## A sample

````md title="plugins/shout/sample.md"
```shout
hello
```
````

`md-export plugins check` converts it, to show that the plugin works.

## Try it

Add the plugin to a config:

```yaml title="md-export.yaml"
version: 1
plugins:
  shout:
    path: ./plugins/shout
```

Then trust the folder, as [plugins are programs](../safety.md), and check it:

```bash
md-export trust add .
md-export plugins check
```

Now it works in any document there:

````md title="document.md"
# Greetings

```shout
good morning
```
````

## Share it

Put the folder in a Git repository, and anyone can [install it from there](index.md#from-git).

If it needs files that don't belong in the repository, such as compiled programs, publish them as archives and list
them in the manifest:

```yaml
command: [./shout]
downloads:
  macos-arm64:
    url: https://github.com/someone/md-export-shout/releases/download/v1.2.0/macos-arm64.tar.gz
  linux-x64:
    url: https://github.com/someone/md-export-shout/releases/download/v1.2.0/linux-x64.tar.gz
```

[The contract](contract.md#downloads) has the rules.

## Start faster

With `runtime: bun`, Bun translates your script and its libraries each time it starts. Bundle them into one file with bytecode, as
the plugins that come with md-export are, and it need not:

```sh
bun build plugin.ts --target=bun --format=cjs --bytecode --outdir=dist
```

Put `plugin.js` and `plugin.js.jsc` of `dist` beside your manifest, and name the script there with `main: plugin.js`. The more libraries
you use, the more it helps.

- **Put any `await` in a function**, as bytecode does not allow one outside: `void run();` can start it.
- **Find your files from the current directory**, which is your plugin's folder: `./data.json`. In a bundle, `import.meta.dir` and
  `__dirname` are the folder on your computer where you built it.
- **Use the version of Bun that md-export has**: `runtimes/bun` in its folder, with `--version`, says which. If a later md-export has
  another, the plugin still works, but starts as slowly as without bytecode.

## Tips

- **Write logs to standard error.** `-vv` shows them, and so does a failure.
- **Report a problem with one node as an error** for its `id`, rather than by failing. The user then sees the line, and
  can choose to carry on.
- **Never read the clock.** Use the request's `date`, so that the same document gives the same result.
- **Use what Bun has.** With `runtime: bun`, all of [Bun's own APIs](https://bun.com/docs/runtime/bun-apis) are there, such as
  `Bun.YAML`, `Bun.XML` and `Bun.color`, and so are [Node's modules](https://bun.com/docs/runtime/nodejs-compat) that it supports.
- **Bring your other dependencies**, ideally [bundled into one file](#start-faster). Nothing is installed for you.
- **In a renderer, let users choose a font from their config's `fonts`.** The request says
  [where its files are](contract.md#fonts).
- **Build with [parts](contract.md#parts)**, such as boxes in your own colours. They work in every format, with nothing to write for each. Here are [two examples](examples.md).
- **Return pictures** as `assets`, and point an image at each with `asset:<name>`.

[The contract](contract.md) has every detail.
