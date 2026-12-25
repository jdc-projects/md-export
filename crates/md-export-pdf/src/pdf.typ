#let doc = json("document.json")
#let options = doc.options
#let size = options.font_size * 1pt
#let line-width = options.line * 1pt

#set document(title: doc.title, author: doc.authors)
#set page(
  paper: options.paper,
  margin: options.margin * 1pt,
  numbering: if options.page_numbers { "1 / 1" },
  footer: if options.page_numbers {
    // Small enough for the margin.
    context align(center, text(size: calc.min(size, 0.5pt * options.margin), box(counter(page).display(both: true))))
  },
)
// Without the other embedded fonts, fonts from this computer could draw characters those have.
#let embedded = ("Libertinus Serif", "DejaVu Sans Mono", "Noto Color Emoji")
#set text(font: (options.font, ..embedded), size: size)
#let (language, ..subtags) = if doc.lang == none { ("en",) } else { doc.lang.split("-") }
#set text(lang: lower(language), region: subtags.find(tag => tag.len() == 2))
#let side = if lower(language) in ("ar", "dv", "fa", "he", "ks", "pa", "ps", "sd", "ug", "ur", "yi") { "right" } else { "left" }
#show raw: set text(font: ("DejaVu Sans Mono", ..embedded), size: 0.85em)
#set raw(tab-size: 4)
#show link: set text(fill: rgb("#0550ae"))
#show heading: set block(above: 1.4em, below: 0.8em, sticky: true)
#show quote.where(block: true): it => block(
  spacing: 1.2em,
  inset: ((side): 10pt, y: 2pt), stroke: ((side): 2pt + luma(200)), it.body,
)
#show table.cell.where(y: 0): strong
// Typst loses a line of a block that crosses a page if notes make the next page too short to keep two lines together.
#show block: set text(costs: if doc.notes.len() > 0 { (widow: 0%, orphan: 0%) } else { (:) })
#set table(stroke: 0.5pt + luma(200), inset: 6pt)

// An empty box lets a line break. Unlike a zero-width space, it is not copied with the text.
#let split(word) = word.clusters().join(box())

// Rules for text apply to their own result too. A font feature that no font has marks what they have seen.
#let seen(body) = text(features: (seen: 0), body)
#let is-seen() = "seen" in text.features

// Splits those of `words`, which are matches in `text`.
#let split-words(text, words) = {
  let end = 0
  for word in words {
    text.slice(end, word.start)
    split(word.text)
    end = word.end
  }
  text.slice(end)
}
#let long-word(shortest) = regex("\\S{" + str(shortest) + ",}")

// Lets those of `words` that are wider than `width` break anywhere, though `body` has them in pieces of several styles.
#let breakable-pieces(width, words, body) = if words.len() == 0 { body } else {
  context {
    let wide = words.filter(word => calc.max(measure(word).width, measure(strong(word)).width) > width)
    if wide.len() == 0 { return body }
    show text: it => context {
      let is-part(piece) = wide.any(word => piece.text in word)
      let pieces = if is-seen() { () } else { it.text.matches(long-word(1)).filter(is-part) }
      // The box is for the end of the piece.
      if pieces.len() == 0 { it } else { seen(split-words(it.text, pieces) + box()) }
    }
    body
  }
}

// Lets a word wider than `width` break anywhere. A rule for each word would fail: Typst takes at most 512 matches in a
// paragraph or block of code.
#let breakable(width, shortest, body) = {
  let long = long-word(shortest)
  show raw.line: it => if long not in it.text { it } else {
    context {
      let fits = measure(it.text).width <= width
      breakable-pieces(width, if fits { () } else { it.text.matches(long).map(word => word.text) }, it)
    }
  }
  show text: it => if long not in it.text { it } else {
    context {
      let is-wide(word) = measure(seen(word.text)).width > width
      let wide = if is-seen() { () } else { it.text.matches(long).filter(is-wide) }
      if wide.len() == 0 { it } else { seen(split-words(it.text, wide)) }
    }
  }
  body
}

// The text of a node, with `edge` between its pieces.
#let edge = "\u{1}"
#let plain(node) = {
  if node.type in ("text", "inlineCode") { node.value }
  else if node.type in ("break", "image") { " " }
  else { node.at("children", default: ()).map(plain).join(edge, default: "") }
}

// Typst's own theme in the colours of GitHub's dark one. Typst only takes themes in this XML.
#let dark = {
  let text = "#e6edf3"
  let rule(scope, ..settings) = {
    let settings = settings.named().pairs().map(((key, value)) => "<key>" + key + "</key><string>" + value + "</string>")
    let scope = if scope != none { "<key>scope</key><string>" + scope + "</string>" }
    "<dict>" + scope + "<key>settings</key><dict>" + settings.join() + "</dict></dict>"
  }
  let rules = (
    rule(none, foreground: text),
    rule("comment, markup.raw", foreground: "#9198a1"),
    rule("markup.bold, markup.heading, entity.name.section, markup.list.term", fontStyle: "bold"),
    rule("markup.italic", fontStyle: "italic"),
    rule("markup.underline", fontStyle: "underline"),
    rule("constant, constant.character.escape, support.macro, entity.name.label, markup.other.reference", foreground: "#79c0ff"),
    rule("keyword, constant.language, variable.language, storage.type, storage.modifier", foreground: "#ff7b72"),
    rule("string, punctuation.definition.math", foreground: "#a5d6ff"),
    rule("entity.name, variable.function, support, entity.other, meta.interpolation", foreground: "#d2a8ff"),
    rule("punctuation.definition.list, meta.annotation, meta.diff.range", foreground: "#d2a8ff"),
    rule("markup.inserted, meta.diff.header.to-file", foreground: "#7ee787"),
    rule("markup.deleted, meta.diff.header.from-file", foreground: "#ffa198"),
    rule("meta.mapping.key.json string.quoted.double.json", foreground: "#7ee787"),
  )
  (text: text, theme: bytes("<plist version=\"1.0\"><dict><key>settings</key><array>" + rules.join() + "</array></dict></plist>"))
}

#let boxes = (
  note: rgb("#0969da"),
  tip: rgb("#1a7f37"),
  important: rgb("#8250df"),
  warning: rgb("#9a6700"),
  caution: rgb("#cf222e"),
)

// A pixel is 0.75pt, as in a browser. Never wider than the page, nor so tall that a heading cannot fit above.
#let picture(node) = {
  let show-at = image.with(node.url.trim("asset:", at: start), alt: node.alt)
  let inline = doc.inline.at(node.url, default: none)
  if inline != none { box(baseline: inline.depth * 1em, show-at(height: inline.height * 1em)) }
  else {
    layout(area => {
      let own = measure(show-at())
      show-at(width: own.width * calc.min(0.75, area.width / own.width, 0.85 * area.height / own.height))
    })
  }
}

#let checkbox(checked) = figure(alt: if checked { "Done" } else { "Not done" }, box(
  width: 0.75em, height: 0.75em, stroke: 0.6pt, radius: 1.5pt, baseline: 0.05em,
  if checked { place(center + horizon, curve(
    stroke: 0.9pt, curve.move((0em, 0.2em)), curve.line((0.17em, 0.37em)), curve.line((0.45em, 0em)),
  )) },
))

#let is-combined = doc.root.at("children", default: ()).any(node => node.type == "part")

#let note-label(name) = label("note:" + name) // no heading has a colon

// The next four take `draw` instead of being inside it: Typst hashes all that a function holds, so making them for each
// node would hash `doc` each time.

// Draws what is in a paragraph, heading or cell.
#let draw-words(node, draw, width: line-width, shortest: 30) = {
  let body = for child in node.at("children", default: ()) { draw(child) }
  let words = plain(node).matches(long-word(shortest)).map(word => word.text)
  if words.len() == 0 { return body }
  let mixed = words.filter(word => edge in word.trim(edge)).map(word => word.replace(edge, ""))
  breakable(width, shortest, breakable-pieces(width, mixed, body))
}

// A paragraph of its own would start on a new line, below the marker.
#let beside(item, draw) = for (index, child) in item.at("children", default: ()).enumerate() {
  if index == 0 and child.type == "paragraph" {
    draw-words(child, draw)
    if item.children.len() > 1 and item.children.at(1).type != "list" { parbreak() }
  } else { draw(child) }
}
#let draw-note(name, draw) = {
  let note = doc.notes.at(name)
  // `context` keeps the note out of the bookmark of a heading.
  context [#footnote(beside(note, draw))#note-label(name)]
}
// Without a number in the text, for notes that only other notes or the header of a table refer to.
#let draw-unseen(names, draw) = {
  show super: none
  for name in names { draw-note(name, draw) }
}

#let draw(node) = {
  let kind = node.type
  let inner = () => for child in node.at("children", default: ()) { draw(child) }
  if kind == "text" { node.value.replace("\n", " ") }
  else if kind == "paragraph" {
    if node.children.len() == 1 and node.children.first().type == "image" { block(picture(node.children.first())) }
    else { par(draw-words(node, draw)) }
  }
  else if kind == "heading" [#heading(level: node.depth, draw-words(node, draw))#label(node.id)]
  else if kind == "emphasis" { emph(inner()) }
  else if kind == "strong" { strong(inner()) }
  else if kind == "delete" { strike(inner()) }
  else if kind == "span" { inner() }
  else if kind == "inlineCode" { raw(node.value) }
  else if kind == "code" {
    let show-code = raw.with(node.value, lang: node.lang, block: true)
    let (fill, code) = if options.dark_code { (rgb("#0d1117"), text(fill: rgb(dark.text), show-code(theme: dark.theme))) }
    else { (luma(246), show-code()) }
    block(fill: fill, inset: 8pt, radius: 3pt, width: 100%, breakable(line-width, 30, code))
  }
  else if kind == "break" { [ ]; linebreak() }
  else if kind == "thematicBreak" { line(length: 100%, stroke: 0.5pt + luma(180)) }
  else if kind == "blockquote" {
    quote(block: true, inner())
  }
  else if kind == "containerDirective" {
    let colour = boxes.at(node.name, default: luma(120))
    let title = node.attributes.at("title", default: none)
    block(
      width: 100%, inset: 10pt, radius: 2pt, fill: colour.lighten(93%), stroke: ((side): 3pt + colour),
      { if title != none { block(text(fill: colour, breakable(line-width, 30, strong(title)))) }; inner() },
    )
  }
  else if kind == "link" {
    if node.target != none { link(label(node.target), inner()) } else { link(node.url, inner()) }
  }
  else if kind == "image" { box(picture(node)) }
  else if kind == "list" {
    let tasks = node.children.all(item => item.checked != none)
    let items = node.children.map(item => {
      if item.checked == none { beside(item, draw) }
      else { grid(columns: (0.75em, 1fr), column-gutter: 0.5em, checkbox(item.checked), beside(item, draw)) }
    })
    if node.ordered { enum(start: node.start, tight: not node.spread, ..items) }
    else if tasks { list(marker: none, body-indent: 0pt, tight: not node.spread, ..items) }
    else { list(tight: not node.spread, ..items) }
  }
  else if kind == "table" {
    let cell(node) = layout(area => draw-words(node, draw, width: area.width, shortest: 2))
    let cells = row => row.children.map(cell)
    let (head, ..rows) = node.children
    table(
      columns: head.children.len(),
      align: node.align.map(side => if side == "right" { right } else if side == "center" { center } else if side == "left" { left } else { start }),
      table.header(..cells(head)),
      ..rows.map(cells).flatten(),
    )
  }
  else if kind == "footnoteReference" {
    if node.first { draw-note(node.identifier, draw); draw-unseen(doc.leads.at(node.identifier).slice(1), draw) }
    else { footnote(note-label(node.identifier)) }
  }
  else if kind == "notes" { for name in node.names { draw-unseen(doc.leads.at(name), draw) } }
  else if kind == "root" { inner() }
  else if kind == "part" { pagebreak(weak: true); inner() }
}
#let front = {
  if doc.title != none { block(below: 1.5em, text(size: 1.8em, weight: "bold", doc.title)) }
  show outline.entry: it => {
    // Those in notes are not listed.
    let heading = doc.contents.at(str(it.element.label), default: none)
    if heading != none {
      let line = { heading.map(draw).join(); [ ]; box(width: 1fr, it.fill); [ ]; it.page() }
      link(it.element.location(), text(fill: black, it.indented(none, line)))
    }
  }
  outline(depth: options.contents_depth, indent: 1.2em)
}
#if is-combined { breakable(line-width, 30, front) }
#draw(doc.root)
