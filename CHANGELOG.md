# Changelog

What changed for those who use md-export or write plugins for it, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

<!-- Each item is one line, as GitHub shows every line break in a release's notes. -->

## [Unreleased]

## [2.9.2] - 2027-01-02

### Fixed

- An SVG without its `xmlns` or `xmlns:xlink`, such as one copied from an HTML page, no longer makes a PDF, image or Word file fail, and shows on an HTML page.
- In a PDF, more letters with marks are there once for a screen reader and in what is copied: one with a mark of its own and another one, such as `Ǜ` with a dot below, a Hebrew one with its vowel, and an Arabic one that comes again in another shape. They were there twice.
- In a PDF, an accent typed as a character of its own no longer loses its letter where the same one is next to it in italics or bold, as in a table. The page looked right already.
- In a design of your own with `title_fill` and no `colour` for boxes, the title of a box without a colour is no longer in the colour that it is on.
- A box of a plugin that has columns and a title, or that is kept on one page, has the design's `colour` for boxes too.
- In a design, `text`, `quiet` and `line` mean md-export's own colours if the design does not set them. What named one, such as `header: { colour: text }`, kept another colour.
- A Word file in Urdu, Kashmiri or Punjabi of Pakistan runs from right to left, as one in Arabic does.
- An HTML page, PDF or PNG runs from right to left too if `lang` says so by a script or country, such as `az-Arab` or `pa-PK`, or is a less common language, such as `syr`. One in `pa`, Punjabi as in India, runs from left to right.
- In a Word file with text from right to left, brackets, spaces and other signs run the way that Unicode says, as on an HTML page. Word could draw one of a pair of brackets at the wrong end.
- In a PDF or PNG that runs from right to left, a key that ends with a sign, such as `<kbd>Ctrl+.</kbd>`, is no longer drawn in two parts on each other.
- In a config that is in a linked folder, a path in a job that starts with `..` goes up from where the link leads, as it does elsewhere. It found nothing. Not on Windows.
- On a runner of your own, jobs that install md-export with the GitHub action at the same time no longer delete each other's install, which could make one fail with “cannot install md-export”.
- A space at the end of the text of a link that says a number, such as `[Table 1 ](#trips)`, is no longer lost with the plugin `numbering`.
- In a chart, a date with its time zone as a name or after `GMT`, such as `1/2/2026 3:04 PM EST`, is no longer read as if it were in UTC.
- In formulas, the brackets of a tall matrix, and other signs that are made longer, no longer have lines that go past their ends.
- A box plot without outliers no longer warns that there is nothing to draw.
- A chart that reads a part of something that is not in the data, such as `datum.a.b`, now gives an error that says so. It was about Vega's own code.
- A chart whose `title` only has a `subtitle` has that as its alternative text, not “[object Object]”.
- In a PDF or PNG with text from right to left, a sign with a vowel that its font lacks, such as `-َ`, is no longer drawn twice. In keys and code, neither is a part of a joined emoji, such as the heart in 👩‍❤️‍👨.
- In the header or footer of a PDF or PNG on very small paper, texts beside each other no longer touch, and words too long for the line break instead of running off the page.
- On small paper, the subtitle of a long title on a block of colour, as in the design `bold`, is no longer larger than the title, and starts where the title does.
- In a PDF or PNG, a very long title on small paper, as on a cover, no longer leaves the page before it empty. On a block of colour, one with a subtitle is smaller, to be on one page.
- A PDF or PNG of ten pages or more, with a page number in a header or footer that has to be smaller to fit, no longer warns that the “document did not converge”.
- In a PDF or PNG, a key with an emoji in its text, such as `<kbd>A 🎉 b</kbd>`, no longer has lines through the middle.

## [2.9.1] - 2027-01-01

### Fixed

- A document with diagrams, charts or formulas takes much less memory again. In 2.9.0 it could take over twice as much as before, and a Word file of a long document two thirds more, as plugins that had nothing more to do kept theirs.
- On Linux, md-export gives the memory of a long document back to the system again while a plugin draws it.

## [2.9.0] - 2027-01-01

### Added

- [`authors`](https://md-export.jdc-projects.dev/front-matter/#authors) in the front matter of a document means the same as `author`, and each can be a table with a `name`, as other tools have them.
- After converting in a terminal, md-export says if there is [a newer version](https://md-export.jdc-projects.dev/install/#hear-of-a-newer-version), and how to get it. It asks GitHub for that at most once a day, and never in CI or if its output goes elsewhere. To turn it off, set `MD_EXPORT_NO_UPGRADE_CHECK=1`, or `upgrade_check: false` in your config.
- Code in Typst (`typ`) has colours in HTML and Word too, not only in PDFs and images.
- For plugins: with [`reuse: true`](https://md-export.jdc-projects.dev/plugins/writing/#one-program-for-many-documents) in its manifest, a plugin is started once for many documents, not for each. We suggest it for every plugin.
- For plugins: `code` in the `draws` of a renderer gives it code in pieces with their colours, so that it needs no syntaxes of its own.

### Changed

- Most plugins that come with md-export start in about half the time or less, as it has them ready to run: a diagram takes about 40 ms less on a laptop. Downloads are about 5 MB larger for it.
- Many documents are converted much faster with plugins, in every format, as md-export no longer starts each plugin again for each document.
- Many documents with code become HTML many times faster: 2,000 short ones in 3 seconds instead of 22 on a laptop. PDFs of them take about a third of the time, and Word files two thirds.
- A document with names in both `author` and `authors` is an error, as they now mean the same. Until now, `authors` was ignored: remove one of them. An `authors` that names nobody, such as a number, is an error too.

### Fixed

- A chart with a label that is too long, and so is cut, no longer has a wide empty space beside it.
- A link with a backslash in its path, such as `docs\page.md`, leads to the same place in a Word file as on an HTML page.
- `{page} / {pages}` in the `above_title` of a design, where there are no page numbers, no longer leaves a lone `/`.
- In a PDF, letters with marks above or below them, such as Arabic ones with vowels, are no longer there twice for a screen reader or in what is copied. The pages looked right already.
- Control characters in a document, such as from `&#1;` or in output copied from a terminal, are no longer in any format. HTML pages and PDFs had them.
- A document with a heading that is longer than a page and has a footnote, in a list, quote or other block, becomes a PDF without tags, with a warning, instead of failing.

## [2.8.0] - 2026-12-31

### Added

- [`--watch`](https://md-export.jdc-projects.dev/command-line/#convert-while-you-write) for `convert` and `run` converts again whenever the document, or anything that it uses, changes.
- `<!-- page break -->` between two blocks of a document [starts a new page](https://md-export.jdc-projects.dev/markdown/#page-breaks-and-wide-pages), in every format that has pages.
- `<!-- landscape -->` puts what comes after it, such as a wide table, [on pages on their side](https://md-export.jdc-projects.dev/markdown/#page-breaks-and-wide-pages), until `<!-- portrait -->`.
- [`subtitle`](https://md-export.jdc-projects.dev/front-matter/) in the front matter of a document, and in a combined job, for a line below the title in every format. Each design has a look for it, which `subtitle` in a design changes, and `{subtitle}` puts it in a header or footer.
- For plugins: `landscape` in the `data` of a block puts it on a page on its side.
- For plugins: the role `subtitle` in `data`, and `subtitle` in the `design` of a request.

### Changed

- `authors`, `design`, `on_error` and `plugins` in the front matter of a document give a warning, as they do nothing there. With `--strict`, that is an error. The names of authors go in `author`.
- A document that is not in UTF-8, and an output in a folder that does not exist, are errors that say so.
- A large picture has no more than 300 pixels for each inch of its place on an A4 page, so that documents with photos are far smaller. [`picture_resolution`](https://md-export.jdc-projects.dev/config/) in the config or a job sets another number, or `original` to keep all of them.
- Large pictures take less memory in every format, and Word files with them are made many times faster.
- A PDF or image takes less memory and time: with many tables about half, and a long one about a third and a fifth less.

### Fixed

- A document with several level 1 headings, the first of which says the same as its `title`, no longer has its title twice with a cover, or with a design that puts something above the title.
- Every format keeps the same links: those to `http:`, `https:`, `mailto:`, `tel:`, `sms:`, `ftp:`, `irc:` and `xmpp:`, and to files beside the document. Word now has `tel:`, `sms:` and the others too. A PDF or image no longer has links such as `file:` or `vscode:`, which could start a program: they become plain text with a warning, as in HTML, so `--strict` then fails.
- Every format gives footnotes the same numbers. In HTML, a footnote that only another one refers to now comes right after that one, as in a PDF and in Word.
- In a PDF, the header of a table is on each of its pages also if one column is much wider than others.
- In a PDF, the header of a narrow table no longer fills page after page, with the text below it off the page.
- A chart whose title has half a character, such as `\ud800`, no longer stops the conversion, nor does a link in a Word file to a long address with emoji that cannot be read.
- A document with `<br>` between two blocks no longer fails with captions that have numbers, or with another plugin that gets the whole document.
- HTML at the very end of a file keeps all of its text. `R&D` as the last word, without a line break after it, became `R`.
- For plugins: a renderer gets footnotes at the end of the document, in the order of their numbers.

## [2.7.0] - 2026-12-30

### Added

- [Captions](https://md-export.jdc-projects.dev/markdown/#captions) for pictures, code, tables, diagrams and charts, in every format: a paragraph that starts with `: ` right after one, or `<figcaption>` and `<caption>` in HTML. A design can set how they look with `captions`.
- The plugin [numbering](https://md-export.jdc-projects.dev/plugins/numbering/) numbers the captions of figures and tables, says their numbers in links to them, and lists them. It is off until you turn it on.
- For plugins: `count` on text asks for a number, and `label` on text in a link says what the caption that it leads to is called.
- For plugins: a paragraph with `caption` in its `data` is the caption of what else is in its box. Renderers that draw them have `captions` in `draws`, and others get ordinary paragraphs.
- [Variables](https://md-export.jdc-projects.dev/variables/): `{{name}}` in a document, a job's `output` and `title`, or a header has the value that `variables` in the config, the job or the front matter gives it, or `--set name=value`.
- The plugin [emoji](https://md-export.jdc-projects.dev/plugins/emoji/) turns names such as `:tada:` into emoji, by GitHub's list. It is off until you turn it on.
- The plugin [qr](https://md-export.jdc-projects.dev/plugins/qr/) draws QR codes, for links on paper. It is off until you turn it on.
- Includes: the option `languages` says what files are, by the end of their names, such as `puml: plantuml` for a plugin of your own.

### Changed

- The title of a picture that stands by itself, as in `![Boat](boat.svg "The harbour")`, is a caption in every format. In HTML it showed only when you pointed at the picture, and a PDF or image left it out. For a picture within text, all but HTML now warn that they leave it out.
- A paragraph that starts with `: ` right after a picture, code block or table is now its caption, without the `: `.
- The plugin `tables` has the priority 80, so that others find a table. One of yours with a priority from 0 to 80 that looks for blocks with the language `table` needs a higher one, and so does one that makes such blocks.
- [Includes](https://md-export.jdc-projects.dev/plugins/includes/#diagrams-and-charts): a `.mmd` or `.mermaid` file is drawn as a diagram, and a `.vl.json` file as a chart if charts are on. To show its code, as before, add `lang: text` to the block, or set `mmd: text` in the new option `languages`.
- `variables` in the front matter of a document now has a meaning. One that another tool uses, and that is not a list of names with a text each, is an error.
- A footnote that is left out, as nothing in the text refers to it or an earlier one has its name, gives a warning. With `--strict`, that is an error.

### Fixed

- PDF: in a list of contents, the page number is at the end of the line also if a heading ends in words of the other direction, such as Arabic in an English document.
- A link without text in Markdown is no longer lost in a document that has HTML too, before a plugin can give it a text.
- Formulas: the lines of tables, such as `\hline` or the bar in `{cc|c}`, are drawn. They were missing, and a table with a frame was a black box.
- Formulas: `\cancelto`, arrows and long division with `\enclose` work. They stopped the conversion with an error.
- PDF and Word: a file without a title in its front matter has its first heading as its title, as HTML does. A PDF had none, which a screen reader or a browser's tab then lacks.
- PDF: a picture that nothing is said of, such as a logo without `alt`, is left out by screen readers, as in HTML.
- A letter that a font of the computer names but does not have, as some do, is taken from another font. It was drawn as a box, and the warning said that it was drawn.
- Word: a link to a file whose name starts like `2:1.md` now leads there.
- Word: a document with the character U+0000 is no longer different from the other formats. Each now shows `�` for it, as CommonMark asks for.
- A footnote whose name is used twice no longer stops the conversion if it refers to another one with a line break in the brackets.
- Word and PDF: a link to a cell in the first row of a table without a header leads to that cell, not to the start of the table.
- A link in a tinted box is readable in each colour that a design can have. With some it was a little too pale.
- PDF and Word: the title of a box without a colour is easier to read, as in HTML.
- Word: the header of a table is never alone at the end of a page.
- Formulas: a colour in quotes, as in `\enclose{circle}[mathcolor="red"]{x}`, works.
- On Windows, many designs that extend each other no longer end md-export without a message.
- A mistake in a design says what must be there, such as a number or a table of settings, not "f64" or "struct".
- Windows: progress fits a window that is narrower than 80 columns.

## [2.6.0] - 2026-12-29

### Added

- In a terminal, md-export [says what it converted](https://md-export.jdc-projects.dev/command-line/#what-it-says), where it is and how long it took, and shows progress if that takes longer than half a second. `--quiet` turns both off. Scripts get neither.

### Changed

- With `--log-format json`, a message with level `INFO` says what was converted.
- Jobs and their files are converted at the same time, as many as suit the computer, which is several times faster for many files. Results, messages and their order stay the same, and a job can still use what an earlier one made. If you write plugins, note that several copies of one may now run at once, and that a transform is usually asked only once in a run for what stays the same, such as for the PDF and the HTML of a document.

## [2.5.1] - 2026-12-29

### Changed

- The docs that `md-export docs` opens look like the website.

### Fixed

- The colours of code in PDF and PNG are now the darker ones that HTML and Word have, which are easier to read, and code is readable on whatever background a design gives it, in every format.
- A design with a paler colour for text keeps its background for code, which became white.
- Diagrams, charts, formulas, emoji and images in a PNG no longer lack a row or column of their pixels, which could cut letters.
- Emoji such as ❤️, ☀️ and ⚠️ are in colour in PDF and PNG too, except in code and keys, and no longer black.
- In PDF, PNG and Word, such emoji and joined ones, such as 👩‍💻, no longer turn every emoji on their line of an SVG of yours into boxes.

## [2.5.0] - 2026-12-29

### Added

- [Designs](https://md-export.jdc-projects.dev/designs/): `design: modern` in your config, or `--design modern`, changes how documents look in PDF, PNG, HTML and Word at once. There are six, you can change their colours, fonts, corners, spacing and tables, number the headings, add a logo, header, footer and cover, and write your own. Mermaid diagrams and charts have its colours too. `md-export designs` makes one to start from, shows what it looks like, and lists those that you can use by name in every project. A design can also come from a Git repository, for several projects to share, and bring its fonts.
- For plugin authors: [each request has the design](https://md-export.jdc-projects.dev/plugins/contract/#designs) that the user chose, if any, and options can follow it. Renderers also get the header and footer to draw.
- [A container image](https://md-export.jdc-projects.dev/install/#with-docker-or-podman), `ghcr.io/jdc-projects/md-export-cli`, for x86-64 and ARM, with nothing in it but md-export and what it needs.
- [Examples](https://md-export.jdc-projects.dev/examples/): whole documents to look at and copy, with the configs that make them.
- [Guides](https://md-export.jdc-projects.dev/guides/pdf-with-mermaid/) for a PDF with Mermaid diagrams, Word, a folder as one PDF, and GitHub Actions, each with files to copy.

### Changed

- The [GitHub action](https://md-export.jdc-projects.dev/ci/) is only tested on Linux runners now. It should still work on those with macOS and Windows.

### Fixed

- On Windows, the install script tries for longer to remove the old version, which a virus scanner may hold open.

## [2.4.0] - 2026-12-28

### Added

- [Contents](https://md-export.jdc-projects.dev/plugins/contents/): a `contents` block becomes a list of the headings after it, with page numbers in a PDF, and a table of contents of Word's own in Word. It is off until you turn it on.
- For plugin authors: [parts](https://md-export.jdc-projects.dev/plugins/contract/#parts) that work in every format. A box can have colours of its own, a list or box a marker of its own, and boxes and other blocks can be beside each other in columns. Text can have a colour, a size and a background, and a block can start a page, have space before it, or stay on one page. Callouts and `<details>` are made of them too.
- For plugin authors: a renderer can say what it draws, with `draws` in its manifest. md-export turns the rest into ordinary Markdown, so a renderer without boxes still gets every word.
- For plugin authors: every heading has the name that links lead to it by, as `id` in its `data`, so that no plugin has to work it out.
- For plugin authors: a link can show the number of the page that it leads to, with dots before it. A renderer that has `draws` in its manifest gets the list of contents of a combined document from md-export.
- For plugin authors: [two complete plugins](https://md-export.jdc-projects.dev/plugins/examples/) to copy, for cards and for an entry of an API reference.

### Changed

- Links to a heading still lead there if a plugin changes its text, adds one with the same text above it, or replaces it. If an included file has a heading like one of the document's own further down, `#setup` now leads to the document's own, as on GitHub.
- Warning callouts have the same colour in every format, slightly darker than before in a PDF and lighter in HTML.
- In Word, the styles of callouts are only in documents that have them. Each colour of box is a style of its own.
- In the contents of a combined PDF or PNG, headings below a level that a document leaves out are one step further in, not two.

### Fixed

- On macOS 27.3, the install script and the GitHub action say so when a download fails. That version's `curl` reports success then, so they blamed the release.

## [2.3.0] - 2026-12-28

### Added

- A [GitHub action](https://md-export.jdc-projects.dev/ci/) that installs md-export, runs the jobs of a repository's config, and shows warnings and errors on their lines in a pull request.

## [2.2.1] - 2026-12-28

### Fixed

- SVGs that give only part of their size, such as a width and a `viewBox`, no longer get an empty band around them in PDF, Word and PNG. They are as large in every format, also with a size in `em` or `rem`.

## [2.2.0] - 2026-12-27

### Added

- Links to places that HTML names, such as "Back to top" to `<a id="readme-top"></a>`, work in every format. They were plain text, with a warning.
- For plugin authors: optional `names` in the [`data` of a node](https://md-export.jdc-projects.dev/plugins/contract/#transforms), the places that start there, and `endNames`, those after code.

### Changed

- A link to a heading works whatever the case of its letters, as on GitHub: `#Images` leads to `## Images` too, in the same document or a combined one.

### Fixed

- In a PDF or image, SVGs and diagrams are as large as in HTML and Word: a third larger than before. A document with many of them may have more pages.
- Photos and screenshots that say how many pixels they have to the inch came out at another size than in HTML and Word, most of them too small, such as those of a Mac's Retina display.
- A plugin that takes every row out of a table no longer makes a PDF fail. The table is left out, in every format.

## [2.1.0] - 2026-12-27

Word documents, HTML in Markdown, and fonts from Google Fonts. Plugins for 2.0 go on working as they are.

### Added

- The website for AI agents: [`llms.txt`](https://md-export.jdc-projects.dev/llms.txt) lists its pages, and each is there in Markdown, with a button that copies it.
- `md-export docs` opens the documentation of the version that you have in your browser, without a network. `--path` only prints where it is. Each release also has that page as a file.
- [HTML in Markdown](https://md-export.jdc-projects.dev/markdown/#html), as GitHub allows it: headings, lists, tables, links, bold and more become what Markdown makes, in every format. Before, a block of HTML was left out with the words in it.
- Images with a size: `<img src="logo.png" width="200">`, in pixels or per cent. As in Markdown, a local image that is missing is an error, where the tag was only left out before.
- `<sub>`, `<sup>`, `<kbd>` and `<mark>`, and `align` for text, images and tables at the centre or right.
- `<details>`, which a reader can open and close in HTML. In a PDF, Word file or image it is always open.
- GIF and WebP images, in every format. Those that move do so in HTML, and a PDF, Word file or image shows their first picture.
- For plugin authors: optional `width`, `height`, `headless`, `align`, `style` and `directiveLabel` in the [`data` of a node](https://md-export.jdc-projects.dev/plugins/contract/#transforms).
- For renderer authors: `images` in the manifest, to get GIF and WebP files as they are. Otherwise they become PNG.
- [Fonts from Google Fonts](https://md-export.jdc-projects.dev/fonts/#from-google-fonts): name them in `fonts` in the config, run `md-export install`, and use them in the `font` option of any format. An HTML page then holds the characters it needs, and a Word file the whole font. Others in the list also draw letters that the built-in fonts lack, such as Japanese, so that a PDF or image looks the same everywhere.
- `md-export install` and `md-export update` also do this for fonts, and `md-export fonts install` and `md-export fonts update` for fonts alone.
- For plugins: a render request has `fonts`, with where the files of each are.
- [A page about fonts](https://md-export.jdc-projects.dev/fonts/): those that are built in, how to choose another, and what to do about other languages.
- [Word](https://md-export.jdc-projects.dev/plugins/docx/) as a format, with `--format docx` or a name ending in `.docx`: a file to edit, with real headings, lists, tables, footnotes and links, highlighted code, and diagrams that stay sharp.

### Changed

- The words in `<script>`, `<style>`, `<iframe>` and `<template>` are always left out, with a warning. Within a line, they used to stay.

### Fixed

- The header of a table in a PDF or image no longer breaks within a word when its column is just wide enough.
- A renderer plugin's error now shows the `line` and `file` that it gave, as a transform's does.

## [2.0.0] - 2026-12-27

This release changes what one command means, and nothing else that you have to act on. 1.x is no longer supported.

### Changed

- **`md-export upgrade` now updates md-export itself.** Before 2.0, that was `md-export update`: change it in your scripts. `md-export update --check` is now `md-export upgrade --check`. Copies of 1.1.0 or later that the install script installed still get here with `md-export update`.
- **`md-export update` now updates what your config uses**, as `md-export plugins update` does, and says so. It asks first, or takes `--yes`.

### Added

- `md-export install` installs all that your config uses, as `md-export plugins install` does for plugins alone.

## [1.3.0] - 2026-12-27

### Added

- [HTML](https://md-export.jdc-projects.dev/plugins/html/) as a format, with `--format html` or a name ending in `.html`: one file that holds everything, in light or dark.
- [PNG](https://md-export.jdc-projects.dev/plugins/png/) as a format, with `--format png` or a name ending in `.png`: one image of the whole document without page breaks, or with `pages: separate` one for each page.
- A renderer plugin may answer with `pages`, a file for each page, instead of `output`.
- Install with [Homebrew](https://md-export.jdc-projects.dev/install/#with-homebrew): `brew install jdc-projects/tap/md-export`.
- Install with [Scoop](https://md-export.jdc-projects.dev/install/#with-scoop) on Windows, from our own bucket. `md-export update` then names Scoop's command.
- Install with [`apt`](https://md-export.jdc-projects.dev/install/#with-apt) or [`dnf`](https://md-export.jdc-projects.dev/install/#with-dnf) on Linux, from our own signed repositories.

## [1.2.0] - 2026-12-26

### Added

- A [website](https://md-export.jdc-projects.dev) with the documentation of each version.
- [Callouts](https://md-export.jdc-projects.dev/plugins/callouts/), such as `> [!NOTE]`, as boxes. Turn on the `callouts` plugin for them.
- [Charts](https://md-export.jdc-projects.dev/plugins/charts/) in Vega-Lite's notation, with data in the document or in files. Turn on the `charts` plugin for them.
- [Includes](https://md-export.jdc-projects.dev/plugins/includes/), which bring in other Markdown files, and code from its own file. Turn on the `includes` plugin for them.
- [Tables](https://md-export.jdc-projects.dev/plugins/tables/) of CSV and JSON files. Turn on the `tables` plugin for them.
- [Maths](https://md-export.jdc-projects.dev/plugins/maths/), such as `$E = mc^2$`, drawn by MathJax. Turn on the `maths` plugin for it. Downloads are about 4 MB larger for it.
- [Plugins from Git repositories](https://md-export.jdc-projects.dev/plugins/#from-git). Name one in the config, then run `md-export plugins install`. No Git is needed. Downloads are about 5 MB larger for it.
- For plugin authors: `downloads` in the manifest, for programs that are not in the repository.

### Changed

- `md-export trust add my.folder/inside` now needs `./` in front, as it could be a web address too.
- `md-export update` no longer needs `curl`, `wget`, a shell or PowerShell.

### Fixed

- Blocks inside a quote are no longer further apart than elsewhere.
- The heading of a box that a plugin makes is no longer left alone at the end of a page.

## [1.1.0] - 2026-12-26

### Removed

- Macs with an Intel processor are no longer supported. Stay on [1.0.0](https://github.com/jdc-projects/md-export/releases/tag/v1.0.0), which still works on them.

### Added

- An archive for Windows on ARM.
- Scripts that install md-export on macOS, Linux and Windows with one command.
- `md-export update`, which updates a copy that those scripts installed. With `--check`, it says whether there is a newer version, however md-export was installed.

### Changed

- The Bun that comes with md-export is now 1.5.0. Downloads are about 27 MB larger for it.

## [1.0.0] - 2026-12-25

The first release. md-export turns a Markdown document into a PDF, with nothing else to install: no browser, and no network.

### Added

- **Markdown as GitHub has it:** tables, task lists, footnotes and highlighted code.
- **Mermaid diagrams**, drawn by Mermaid itself.
- **A config file** for the paper size, font, contents and other options, for one project, your account or the whole computer.
- **Jobs**, which convert a set of files, or combine them into one document with its own contents.
- **Plugins in any language**, to change a document or write another format. A downloaded project can add them only once you trust it.

[Unreleased]: https://github.com/jdc-projects/md-export/compare/v2.9.2...trunk
[2.9.2]: https://github.com/jdc-projects/md-export/compare/v2.9.1...v2.9.2
[2.9.1]: https://github.com/jdc-projects/md-export/compare/v2.9.0...v2.9.1
[2.9.0]: https://github.com/jdc-projects/md-export/compare/v2.8.0...v2.9.0
[2.8.0]: https://github.com/jdc-projects/md-export/compare/v2.7.0...v2.8.0
[2.7.0]: https://github.com/jdc-projects/md-export/compare/v2.6.0...v2.7.0
[2.6.0]: https://github.com/jdc-projects/md-export/compare/v2.5.1...v2.6.0
[2.5.1]: https://github.com/jdc-projects/md-export/compare/v2.5.0...v2.5.1
[2.5.0]: https://github.com/jdc-projects/md-export/compare/v2.4.0...v2.5.0
[2.4.0]: https://github.com/jdc-projects/md-export/compare/v2.3.0...v2.4.0
[2.3.0]: https://github.com/jdc-projects/md-export/compare/v2.2.1...v2.3.0
[2.2.1]: https://github.com/jdc-projects/md-export/compare/v2.2.0...v2.2.1
[2.2.0]: https://github.com/jdc-projects/md-export/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/jdc-projects/md-export/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/jdc-projects/md-export/compare/v1.3.0...v2.0.0
[1.3.0]: https://github.com/jdc-projects/md-export/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/jdc-projects/md-export/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/jdc-projects/md-export/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/jdc-projects/md-export/releases/tag/v1.0.0
