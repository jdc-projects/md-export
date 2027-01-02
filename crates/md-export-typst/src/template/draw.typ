// Draws a node, and all in it.
#import "design.typ": *
#import "headings.typ": *
#import "words.typ": *
#import "pictures.typ": *
#import "boxes.typ": *
#import "notes.typ": *
#import "tables.typ": *

// Blocks one after the other whose pages are turned the same way.
#let in-runs(nodes) = {
  let runs = ()
  for node in nodes {
    let is-turned = data-of(node, "landscape") == true and options.turned != none
    if runs.len() == 0 or runs.last().first() != is-turned { runs.push((is-turned, ())) }
    runs.last().last().push(node)
  }
  runs
}

// `width` is at most that of a line where the node is, and `is-inside` is whether it is right in an item of a list.
#let draw(node, width: line-width, is-inside: false) = {
  let kind = node.type
  // Typst remembers each call of a function of ours, with a hash of all in `node`, so small ones have a cost here.
  let data = node.at("data", default: (:))
  let inner(narrower: 0pt) = for child in node.at("children", default: ()) { draw(child, width: width - narrower) }
  if data.len() > 0 {
    if data.at("newPage", default: none) == true and not options.is_whole { pagebreak(weak: true) }
    let space = data.at("space", default: none)
    if space != none and data.at("role", default: none) == "cover" {
      // On low paper, it starts higher up, to be one page.
      let has-subtitle = doc.root.children.any(node => data-of(node, "role") == "subtitle")
      context v(calc.min(space * size, calc.max(0pt,
        if has-subtitle { 0.4 * (page-height() - 330pt) } else { 0.3 * (page-height() - 200pt) })))
    } else if space != none { v(space * size) }
  }
  if kind != "paragraph" and "place" in node { anchor(node) }
  if kind == "text" and data.len() == 0 and "pieces" not in node { text(features: (from: node.at("from", default: 0)), node.value) }
  else if kind == "text" and data.at("filler", default: none) == true and not options.is_whole { [ ]; way-mark(); box(width: 1fr, repeat(gap: 0.15em)[.]); [ ] }
  else if kind == "text" {
    styled(node, if "pieces" not in node { starts(node.at("from", default: 0), node.value) } else { in-pieces(node.pieces, is-italic: node.is_italic) })
  }
  else if kind == "paragraph" {
    if node.children.len() == 1 and node.children.first().type == "image" {
      let picture = { anchor(node); anchor(node.children.first()); picture(node.children.first(), width) }
      if node.children.first().url in doc.inline and side-of(node) == none { align(center, block(picture)) } // a formula of its own
      else { aligned(node, block(picture)) }
    }
    else if data.at("role", default: none) == "subtitle" {
      // As close to the title as the design says, whatever that has below it.
      v(space-of("subtitle", "above", 0.3) + around-lines(scale-of(1)) * size, weak: true)
      let is-out = node.at("is-out", default: false)
      let is-on-block = node.at("is-on-block", default: false)
      let most = if is-out { width + indent } else if is-on-block { width - 0.6 * scale-of(1) * size - 8pt } else { width }
      let beside = if is-on-block { 0.3em * scale-of(1) + 4pt } else { 0pt } // as the title has
      let scale = largest(node)
      let line = context {
        // As that of the title, it is smaller on small paper, but no smaller than the text there.
        let text-size = text.size.to-absolute()
        let own = calc.max(calc.min(scale * text-size, line-width / 16), text-size)
        set text(size: own / scale, ..heading-font)
        set par(leading: 0.5em, justify: false)
        par(fit(most, node.text, { anchor(node); inner() }, scale: scale))
      }
      block(width: 100%, sticky: true, below: space-of("subtitle", "below", 1) + around-lines(1) * size, pad(
        ..if is-out { ((side): -indent) },
        ..if is-on-block { (bottom: 0.4 * size) },
        aligned(node, [#block(width: 100%, inset: (x: beside), line)#subtitle-line]),
      ))
    }
    else { aligned(node, spaced(node, par(fit(width, node.text, { anchor(node); inner() }, scale: largest(node))))) }
  }
  else if kind == "heading" {
    // Inside the heading, `fit` would keep the text out of its bookmark.
    // Nothing but space may be before a title, so to keep it with what follows would leave a page empty before a very long one.
    show heading: set block(sticky: false) if data.at("role", default: none) in ("title", "cover")
    aligned(node, spaced(node, fit(width, node.text, [#heading(level: node.depth, inner())#label(node.id)], scale: calc.max(1.4, scale-of(node.depth)) * largest(node))))
  }
  else if kind == "emphasis" { emph(inner()) }
  else if kind == "strong" { strong(inner()) }
  else if kind == "delete" { strike(inner()) }
  else if kind == "span" { inner() }
  else if kind == "inlineCode" {
    let is-key = "kbd" in node.at("data", default: (:)).at("style", default: ())
    let words = if "pieces" in node { in-pieces(node.pieces, is-italic: node.is_italic) }
    styled(node, if words == none { starts(node.at("from", default: 0), if is-key { node.value } else { raw(node.value) }) }
    else { show raw: words; raw(node.value) })
  }
  else if kind == "code" {
    let code = raw(node.value, block: true)
    let (fill, code) = if options.dark_code { (rgb("#0d1117"), text(fill: rgb("#e6edf3"), code)) }
    else { (colour("code", "fill", default: luma(246)), code) }
    let (lines, drawn) = (node.lines, node.drawn)
    show raw.line: it => fit-line(width - 16pt, it, lines, drawn.at(it.number - 1, default: none))
    let edge = line-of(of("code", "line", default: (:)))
    let border = of("code", "border")
    let stroke = if border == "all" { edge } else if border == "ends" { (y: edge) }
    set par(leading: 0.65em)
    block(fill: fill, stroke: stroke, inset: 8pt, radius: of("code", "radius", default: 3) * 1pt, width: 100%, { code; anchor(node, key: "end") })
  }
  else if kind == "break" { [ ]; linebreak() }
  else if kind == "thematicBreak" { line(length: 100%, stroke: 0.5pt + line-colour(luma(180))) }
  else if kind == "blockquote" {
    quote(block: true, inner(narrower: quote-indent))
  }
  else if kind == "containerDirective" {
    let mark = data.at("marker", default: none)
    if data.at("columns", default: none) != none { block(width: 100%, beside-each-other(node, width, draw)) }
    else if mark == none { boxed(node, width, draw) }
    else if mark == "" {
      let title = node.at("title", default: none)
      grouped(node, if is-captioned(node) { (below: 1.5em * spacing) } else { (:) }, if is-captioned(node) { captioned(node, width, draw) } else { if title != none { block(sticky: true, fit-text(width, title)) }; inner() })
    }
    else { marked(node, mark, width, draw) }
  }
  else if kind == "link" and data.at("page", default: none) == true and node.target != none and not options.is_whole {
    let to = label(node.target)
    link(to, context {
      let places = query(to)
      if places.len() > 0 { str(counter(page).at(places.first().location()).first()) }
    })
  }
  else if kind == "link" {
    if node.target != none { link(label(node.target), inner()) } else { link(node.url, inner()) }
  }
  else if kind == "image" { box(picture(node, width)) }
  else if kind == "list" and data.at("role", default: none) == "contents" {
    let _ = node.data.remove("role")
    show link: set text(fill: ink)
    draw(node, width: width, is-inside: is-inside)
  }
  else if kind == "list" {
    let tasks = node.children.all(item => item.checked != none)
    let mark = data.at("marker", default: none)
    let indent = if mark == "" and is-inside { 1.2 * size } else { 0pt }
    // A little more than what the markers take.
    let digits = if node.ordered { str(node.start + node.children.len()).len() } else { 0 }
    let marker = if mark == "" or tasks and not node.ordered { 0 }
      else if mark != none { 1.3 * mark.clusters().len() + 0.5 }
      else { 1.3 + 0.6 * digits }
    let checkbox-room = if node.children.any(item => item.checked != none) { 1.3 } else { 0 }
    let width = width - (marker + checkbox-room) * size - indent
    let beside = beside.with(draw: draw.with(width: width, is-inside: true), width: width)
    let items = node.children.map(item => {
      if item.checked == none { beside(item) }
      else { grid(columns: (0.75em, 1fr), column-gutter: 0.5em, checkbox(item.checked), beside(item)) }
    })
    if mark == "" {
      let bare = list(marker: none, indent: indent, body-indent: 0pt, tight: not node.spread, ..items)
      if is-inside { bare } else { block(bare) } // or its first line would look like one of the paragraph before
    }
    else if tasks and not node.ordered { list(marker: none, body-indent: 0pt, tight: not node.spread, ..items) }
    else if mark != none { list(marker: mark, tight: not node.spread, ..items) }
    else if node.ordered { enum(start: node.start, tight: not node.spread, ..items) }
    else { list(tight: not node.spread, ..items) }
  }
  else if kind == "table" {
    // Drawn outside `layout`, whose function would otherwise hold `draw`, and so `doc`.
    let cell(node, column, before: none) = {
      let body = { before; anchor(node); for child in node.at("children", default: ()) { draw(child) } }
      // `layout` takes much memory, so only cells that need it have it.
      aligned(node, if is-narrow(node, column) { body } else { layout(area => {
        set image(width: area.width)
        fit(area.width, node.text, body)
      }) })
    }
    let cells(row, widths) = row.children.enumerate().map(((index, node)) => {
      cell(node, widths.at(index), before: if index == 0 { anchor(row) })
    })
    let has-header = not node.at("data", default: (:)).at("headless", default: false)
    let (head, ..rows) = node.children
    let columns = head.children.len()
    // A picture may take 85% of a page.
    let most = if rows.any(has-picture) { 0.1 } else { 0.4 }
    let header(widths) = {
      let head = cells(head, widths)
      let tallest(widths) = {
        let heights = head.zip(widths).map(((cell, width)) => measure(block(width: calc.max(1pt, width - 2 * cell-inset), cell)).height)
        calc.max(..heights) / page-height()
      }
      let height = tallest(widths)
      if height >= most { height = tallest(shared-columns(node.children, head, width)) }
      // Typst cuts off a header longer than a page.
      if not has-header or height > 0.9 { head } else { (table.header(repeat: height < most, ..head),) }
    }
    let head-colour = colour(of("tables", "header", default: (:)), "colour", default: ink)
    show table.cell.where(y: 0): it => if has-header { set text(fill: head-colour); on-block(of("tables", "header", default: (:)), strong(it)) } else { it }
    set par(justify: false)
    let place(body) = if side-of(node) == none and of("tables", "align") == "center" { align(center, body) } else { aligned(node, body) }
    let end = if of("tables", "lines") == "ends" { (table.hline(stroke: table-line("line", 0.75pt + line-colour(luma(200)))),) } else { () }
    place(context {
      let own = if node.children.any(has-picture) { none } else { full-columns(node.children, columns, width) }
      // Those that Typst makes narrower than their share are as wide as what is in them.
      let widths = if own != none { own } else { (width / columns,) * columns }
      table(
        columns: if own != none { own.map(own => own / 1pt * 1fr) } else { columns },
        ..table-look(has-header),
        align: node.align.map(side => if side == "right" { right } else if side == "center" { center } else if side == "left" { left } else { start }),
        ..header(widths),
        ..rows.map(row => cells(row, widths)).flatten(),
        ..end,
      )
    })
  }
  else if kind == "footnoteReference" {
    if node.first { draw-note(node.identifier, draw); draw-unseen(doc.leads.at(node.identifier).slice(1), draw) }
    else { footnote(note-label(node.identifier)) }
  }
  else if kind == "notes" { for name in node.names { draw-unseen(doc.leads.at(name), draw) } }
  else if kind == "root" or kind == "part" {
    if kind == "part" { if options.is_whole { line(length: 100%, stroke: 0.5pt + luma(180)) } else { pagebreak(weak: true) } }
    let lead = of("body", "lead")
    let before = none
    for (is-turned, children) in in-runs(node.at("children", default: ())) {
      let width = if is-turned { width + (options.turned.line - options.line) * 1pt } else { width }
      let drawn = for child in children {
        if child.type == "heading" and is-out(child.depth) {
          // Only here, as one in a box is not.
          show heading: it => block(width: 100%, sticky: true,
            pad(..((side): -indent), block(..room-of(look-of(it.level), scale-of(it.level)), on-block(look-of(it.level), it.body))))
          draw(child, width: width + indent)
        }
        else if data-of(child, "role") == "subtitle" { draw((..child, is-out: true), width: width) }
        else if lead != none and before == 1 and child.type == "paragraph" {
          set text(size: lead.at("size", default: 1) * size, fill: colour(lead, "colour", default: ink))
          draw(child, width: width)
        }
        else if child.type == "part" { draw(child, width: width) }
        else { lined(draw(child, width: width)) }
        before = if child.type == "heading" { child.depth } else if data-of(child, "role") == "subtitle" { before }
      }
      if is-turned { set page(flipped: true); drawn } else { drawn }
    }
  }
}
