# Black-box tests

Run with `mise run test`. Each `cases/<suite>/<name>/case.toml` is one test, run in a copy of its directory:

```toml
args = ["convert", "page.md"]
stdin = ""                              # this and the next six are optional
env = { SOURCE_DATE_EPOCH = "0" }       # 2026-01-31 09:00 UTC by default
links = { "inside.png" = "../out.png" } # symbolic links to make first
files = { "sub/a.txt" = "Text" }        # to write first, instead of keeping them beside case.toml
shared = ["page.md"]                    # to copy from the directory of the suite
trust = ["."]                           # directories whose configs may add plugins
unix_only = false                       # true skips it on Windows

[expect]
code = 0
stdout = []                             # each must appear; an empty list means no output at all
stderr = ["WARN page.md: line 1: "]
stderr_lines = 1                        # optional: how many there are, where more would be a mistake
absent = ["started"]                    # optional: files that must not exist afterwards

[expect.made]                           # optional: all that directories and zip archives hold, with some of each file's text
"out.zip" = [["a.txt", "Text"]]         # a second run must give the same bytes

[pdf]                                   # optional: checks the PDF, and that a second run gives the same bytes
file = "page.pdf"                       # or "-" for stdout
pages = 1
text = ["Each must appear"]             # whitespace is ignored

[html]                                  # optional: checks that the page is safe and well formed, and the same again
file = "page.html"
has = ["<h1 id="]                       # as they are, with `…` for data in base64
```

`[docx]` with a `file` checks a Word file in the same way: `has` is what must appear in its XML, and the file has nothing
that Word would repair, refuse or load, by our own rules in [`docx/`](tests/cases/docx/mod.rs). `mise run test-looks` also checks the Word files
of the cases, the examples and the random documents by the [rules of the format](tests/looks/word_format.rs).

`approved_word = ["document", "styles"]` compares these parts of the Word file, by how their names start, with `approved-word.xml` beside the
`case.toml`, as [approved pages](#approved-pages) do with a PDF. It shows a change of any size, colour or distance that Word is told. In
`corpus/` and `designs/` it needs no `[docx]`. Name only the parts that the case is about, as each change to those changes the file.

`approved_page = true`, in the corpus and the designs, compares what the HTML page shows with `approved-page.html` beside the case. The pictures
that plugins draw are in it as SVG, with an element on each line. Other pictures and fonts are only `…`. Text in
scripts that our own fonts lack has one of the computer, so such a page cannot be compared.

A `user/` directory in the case fills its user config directory, which is empty otherwise. In the output, `USER/` stands
for the path of that directory, and `HERE` for the current one. The tests fail on a computer with a global config, as every case would use it.

The other `[pdf]` checks are in [`pdf.rs`](tests/cases/pdf.rs).

`[png]` with a `file` compares it with `image.png`.

Every page in `corpus/` and `designs/` is also converted to HTML, which must be safe and well formed, to a Word file and to PNG.

These formats and the PDF must also say the same: the same text, headings, items, cells, links, notes, pictures and warnings. No word of
the Markdown may be missing without a warning. [`agree/`](tests/cases/agree/mod.rs) compares them, and has the list of differences that
are meant. Each file in `cases-that-differ/` has two documents, of which `one` becomes HTML and `other` the other formats, and what
the comparison must find.

## Random documents

Each file in `random/` is a run that makes documents, converts them to every format and checks what must be true of any: md-export
does not crash or hang and says why it refuses one, the formats say the same, a second run gives the same bytes (but PNG is not
tried again), and the files are sound and safe. `sensible` documents are built from all that Markdown can hold, and may not lose a word.
`damaged` ones are pages of the corpus with parts cut, copied and put in. `planted` puts a mistake in, to see that it is found.

Those with `settings` also vary the options of our plugins and a design, and add the samples of plugins. What there is comes from the
plugins' manifests and the JSON Schema of designs, so each new one is among them, though only the weekly run is long enough to try them all. If they do not say what it can be, the run fails until
[`settings.rs`](tests/cases/random/settings.rs) does. With `right` ones, all must work as without. With a `wrong` one, a message names it, and nothing is made.

A failure prints the document and the settings, made as short as they can be, and its seed. To repeat it:

```sh
MD_EXPORT_RANDOM=<number> MD_EXPORT_SEED=<seed> mise run test-random
```

Once it is fixed, that document becomes a case. `mise run test-random` alone tries many with a new seed, as a weekly workflow does, which
opens an issue if one fails. It then checks their Word files by the rules of the format, which needs a container.

It also tries many timings of jobs, as `tests/timing.rs` does with a few. A failure there prints only the seed, which repeats it in the same way.

## Mermaid's examples

The `mermaid-examples` cases hold every example in the documentation of Mermaid 13.0.0, which is under the MIT
licence. Those that give warnings, such as for layouts it publishes separately, are in a case of their own.

## Approved pages

Each PDF's pages must look like `page-1.png` and so on beside its `case.toml`, unless it has
`look = false`. Pages that do not are saved under `target/tmp/cases`. To accept them, run `mise run approve`,
then look at every changed image before committing it.
The same goes for each `approved-word.xml` and `approved-page.html`, whose changes show as text.

How HTML looks in a browser is in `looks/html`, and how Word files look in LibreOffice in `looks/word`. `mise run test-looks` compares them, and `approve` replaces them too, so both need
[Podman](https://podman.io) or Docker to be running. `MD_EXPORT_APPROVE=1 mise run test` replaces the rest without it.
