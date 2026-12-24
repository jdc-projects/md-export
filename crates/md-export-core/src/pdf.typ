#let doc = json("document.json")
#let options = doc.options
#let size = eval(options.font_size)

#set document(title: doc.title, author: doc.authors)
#set page(
  paper: options.paper,
  margin: eval(options.margin),
  numbering: if options.page_numbers { "1 / 1" },
)
#set text(font: options.font, size: size)
#let (language, ..subtags) = if doc.lang == none { ("en",) } else { doc.lang.split("-") }
#set text(lang: lower(language), region: subtags.find(tag => tag.len() == 2))
#show raw: set text(font: "DejaVu Sans Mono", size: 0.85em)
#show link: set text(fill: rgb("#0550ae"))
#show heading: set block(above: 1.4em, below: 0.8em, sticky: true)
#show quote.where(block: true): it => block(
  spacing: 1.2em,
  inset: (left: 10pt, y: 2pt), stroke: (left: 2pt + luma(200)), it.body,
)
#show table.cell.where(y: 0): strong
#set table(stroke: 0.5pt + luma(200), inset: 6pt)

#let boxes = (
  note: rgb("#0969da"),
  tip: rgb("#1a7f37"),
  important: rgb("#8250df"),
  warning: rgb("#9a6700"),
  caution: rgb("#cf222e"),
)

#let find(node, type) = {
  if node.type == type { (node,) } else { () }
  for child in node.at("children", default: ()) { find(child, type) }
}
#let notes = (:)
#for note in find(doc.root, "footnoteDefinition") { notes.insert(note.identifier, note) }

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

#let checkbox(checked) = box(
  width: 0.75em, height: 0.75em, stroke: 0.6pt, radius: 1.5pt, baseline: 0.05em,
  if checked { place(center + horizon, curve(
    stroke: 0.9pt, curve.move((0em, 0.2em)), curve.line((0.17em, 0.37em)), curve.line((0.45em, 0em)),
  )) },
)

#let draw(node) = {
  let kind = node.type
  let inner = () => for child in node.at("children", default: ()) { draw(child) }
  // A paragraph of its own would start on a new line, below the marker.
  let beside = item => for (index, child) in item.at("children", default: ()).enumerate() {
    if index == 0 and child.type == "paragraph" {
      for part in child.children { draw(part) }
      if item.children.len() > 1 and item.children.at(1).type != "list" { parbreak() }
    } else { draw(child) }
  }
  if kind == "text" { node.value.replace("\n", " ") }
  else if kind == "paragraph" {
    if node.children.len() == 1 and node.children.first().type == "image" { block(picture(node.children.first())) }
    else { par(inner()) }
  }
  else if kind == "heading" [#heading(level: node.depth, inner())#label(node.id)]
  else if kind == "emphasis" { emph(inner()) }
  else if kind == "strong" { strong(inner()) }
  else if kind == "delete" { strike(inner()) }
  else if kind == "span" { inner() }
  else if kind == "inlineCode" { raw(node.value) }
  else if kind == "code" {
    block(fill: luma(246), inset: 8pt, radius: 3pt, width: 100%, raw(node.value, lang: node.lang, block: true))
  }
  else if kind == "break" { linebreak() }
  else if kind == "thematicBreak" { line(length: 100%, stroke: 0.5pt + luma(180)) }
  else if kind == "blockquote" {
    quote(block: true, inner())
  }
  else if kind == "containerDirective" {
    let colour = boxes.at(node.name, default: luma(120))
    let title = node.attributes.at("title", default: none)
    block(
      width: 100%, inset: 10pt, radius: 2pt, fill: colour.lighten(93%), stroke: (left: 3pt + colour),
      { if title != none { block(text(fill: colour, strong(title))) }; inner() },
    )
  }
  else if kind == "link" {
    if node.target != none { link(label(node.target), inner()) } else { link(node.url, inner()) }
  }
  else if kind == "image" { box(picture(node)) }
  else if kind == "list" {
    let tasks = node.children.all(item => item.checked != none)
    let items = node.children.map(item => {
      if item.checked == none { beside(item) }
      else { grid(columns: (0.75em, 1fr), column-gutter: 0.5em, checkbox(item.checked), beside(item)) }
    })
    if node.ordered { enum(start: node.start, tight: not node.spread, ..items) }
    else if tasks { list(marker: none, body-indent: 0pt, tight: not node.spread, ..items) }
    else { list(tight: not node.spread, ..items) }
  }
  else if kind == "table" {
    let cells = row => row.children.map(cell => for child in cell.at("children", default: ()) { draw(child) })
    let (head, ..rows) = node.children
    table(
      columns: head.children.len(),
      align: node.align.map(side => if side == "right" { right } else if side == "center" { center } else { left }),
      table.header(..cells(head)),
      ..rows.map(cells).flatten(),
    )
  }
  else if kind == "footnoteReference" {
    // A second reference shares the first one's note.
    context {
      let mark = label("note-" + node.identifier)
      if query(selector(mark).before(here())).len() > 0 { footnote(mark) }
      else [#footnote(beside(notes.at(node.identifier)))#mark]
    }
  }
  else if kind == "root" { inner() }
}
#draw(doc.root)
