// Boxes, columns, and what is on one page.
#import "design.typ": *
#import "words.typ": *

// With the marker beside its title, or else the first of its nodes.
#let marked(node, mark, width, draw) = {
  let title = node.at("title", default: none)
  let children = node.at("children", default: ())
  let start = if title == none and children.len() > 0 { children.first() }
  let is-heading = start != none and start.type == "heading"
  let scale = if is-heading { scale-of(start.depth) } else { 1 }
  let is-triangle = mark == "▼" // which no font of ours for text has
  // No character is wider.
  let width = width - if is-triangle { size } else { (1.3 * scale * mark.clusters().len() + 0.5) * size }
  let first = if title != none { fit-text(width, title) } else if start != none { draw(start, width: width) }
  let others = if start != none { children.slice(1) } else { children }
  let is-title = title != none or is-heading or start != none and data-of(start, "directiveLabel") == true
  let drawn = if is-triangle { polygon(fill: luma(90), (0pt, 0pt), (0.6 * size, 0pt), (0.3 * size, 0.45 * size)) } else { text(size: scale * size, mark) }
  let down = if is-triangle { (0.5 * scale - 0.35) * size } else { 0pt }
  let rest = for child in others { draw(child, width: width) }
  let has-rest = others.len() > 0
  // It holds only what is drawn, as others do.
  context {
    let room = if is-triangle { size } else { measure(drawn).width + 0.5 * size }
    block(width: 100%, inset: ((side): room), {
      let out = if side == "left" { -room } else { room }
      block(width: 100%, sticky: has-rest and is-title, {
        place(if side == "left" { left } else { right }, dx: out, dy: down, pdf.artifact(drawn))
        first
      })
      rest
    })
  }
}

// How it is drawn, and what is in it. Without a look, it is a plain box. Otherwise it has only what that says.
#let box-of(node, width, draw) = {
  let look = data-of(node, "look")
  let look = if look == none or look.len() == 0 { (:) } else { look }
  let (accent, fill, border) = ("accent", "fill", "border").map(key => colour-of(look, key))
  let accent = if look.len() == 0 { colour-of((accent: "quiet"), "accent") } else { accent }
  let title = node.at("title", default: none)
  let stroke = (:)
  if border != none { stroke.rest = 0.75pt + border }
  let around = of("boxes", "border")
  if around != none and border == none and accent != none {
    let own = line-of((colour: accent.to-hex(), ..around), width: 0.75pt)
    stroke.rest = own
  }
  let bar = of("boxes", "bar", default: 3) * 1pt
  if accent != none and bar > 0pt { stroke.insert(side, std.stroke(paint: accent, thickness: bar, cap: "butt")) }
  let is-tinted = of("boxes", "tint", default: true)
  let style = (
    inset: 10pt, radius: of("boxes", "radius", default: 2) * 1pt, stroke: stroke,
    fill: if fill != none { fill } else if accent != none and is-tinted { accent.lighten(93%) },
  )
  let title-colour = colour-of(look, "title")
  let title-colour = if title-colour != none { title-colour } else if accent != none { accent } else { ink }
  // Up to the edges of the box.
  let title-style = if of("boxes", "title_fill") == true and accent != none {
    (width: 100%, fill: accent, outset: (x: 10pt, y: 5pt), stroke: (bottom: stroke.at("rest", default: none)), below: 14pt)
  } else if design.len() > 0 { (below: 0.95em) } else { (:) }
  (style: style, body: {
    if title != none and "fill" in title-style { v(-5pt) }
    if title != none { block(sticky: true, ..title-style, text(fill: title-colour, strong(fit-text(width - 20pt, title)))) }
    for child in node.at("children", default: ()) {
      // Which only a subtitle looks at.
      draw((..child, is-on-block: fill != none), width: width - 20pt)
    }
  })
}

// Keeps on one page what fits there. Typst cuts off what cannot break and is longer, so that has to be measured. What is in
// it is whole then too, and is not measured again.
#let whole(body) = { set block(breakable: false); body }
#let fits(width, body) = measure(width: width, body).height < 0.9 * page-height()

// No heading has such a label, as it has a space.
#let subtitle-line = label("the subtitle")

#let grouped(node, style, body) = {
  let drawn = block(width: 100%, ..style, body)
  if data-of(node, "group") == none or options.is_whole { return drawn }
  // Typst fails to write the PDF if a title goes on to the next page, and that has a footnote.
  if data-of(node, "role") in ("title", "cover") {
    // Large letters on small paper could fill the page, so these are smaller then.
    let at(scale) = {
      show heading: set block(sticky: false)
      show heading: set text(size: scale * scale-of(1) * size)
      show subtitle-line: set text(size: scale * size)
      set text(size: calc.max(scale, 0.65) * size)
      drawn
    }
    let has-subtitle = node.children.any(child => data-of(child, "role") == "subtitle")
    let is-lower(it, most) = measure(width: page-line() * 1pt, it).height < most * page-height()
    return context {
      let scale = (1, 0.8, 0.65).find(scale => is-lower(whole(at(scale)), if has-subtitle { 0.42 } else { 0.5 }))
      // A very long title, or many authors, may have most of the page.
      let scale = if scale == none and is-lower(whole(at(0.5)), 0.8) { 0.5 } else { scale }
      if scale != none { whole(at(scale)) } else { at(0.35) }
    }
  }
  context if not block.breakable { drawn } else {
    layout(area => {
      // Typst would leave the footnotes of a block on the page before, but not those of a cell.
      let one = grid(columns: (1fr,), std.grid.cell(breakable: false, whole(drawn)))
      if fits(area.width, one) { one } else { drawn }
    })
  }
}

// With the caption first or last. What Typst knows as a figure has the tags for one.
#let captioned(node, width, draw) = {
  let children = node.children
  let is-above = data-of(children.first(), "caption") == true
  let caption = children.remove(if is-above { 0 } else { -1 })
  let look = of(design, "captions", default: (:))
  let letters = (
    size: look.at("size", default: 0.9) * 1em,
    weight: look.at("weight", default: "regular"),
    style: if look.at("italic", default: false) { "italic" } else { "normal" },
    fill: colour("captions", "colour", default: colour("colours", "quiet", default: rgb("#59636e"))),
  )
  let _ = caption.data.remove("caption")
  figure(
    { for child in children { draw(child, width: width) } },
    kind: "captioned", supplement: none, numbering: none, outlined: false,
    caption: figure.caption(position: if is-above { top } else { bottom }, { set text(..letters); set par(justify: false); draw(caption, width: width) }),
  )
}

#let is-captioned(node) = node.at("children", default: ()).any(child => data-of(child, "caption") == true)
#let boxed(node, width, draw) = {
  let (style, body) = box-of(node, width, draw)
  grouped(node, style, body)
}

// The children beside each other. A box is the cell itself, so that all in a row are as tall.
#let beside-each-other(node, width, draw) = {
  let shares = node.data.columns
  let count = shares.len()
  let gap = calc.min(size, width / (4 * count))
  let cells = node.at("children", default: ()).enumerate().map(((index, child)) => {
    let width = (width - (count - 1) * gap) * shares.at(calc.rem(index, count)) / shares.sum()
    let is-box = child.type == "containerDirective" and data-of(child, "marker") == none and data-of(child, "columns") == none
    if not is-box { return (style: (:), body: draw(child, width: width)) }
    let (style, body) = box-of(child, width, draw)
    let _ = style.remove("radius") // which a cell cannot have
    (style: style, body: { anchor(child); body })
  })
  let rows = cells.chunks(count)
  let grid = grid.with(columns: shares.map(share => share * 1fr), column-gutter: gap, row-gutter: size)
  let row(cells, is-whole) = cells.map(it => {
    if is-whole { std.grid.cell(breakable: false, ..it.style, whole(it.body)) } else { std.grid.cell(..it.style, it.body) }
  }) + range(count - cells.len()).map(_ => [])
  let all(is-whole) = grid(..rows.map(cells => row(cells, is-whole(cells))).flatten())
  if options.is_whole { return all(_ => false) }
  // Drawn outside `layout`, whose function would otherwise hold `draw`, and so `doc`.
  context if not block.breakable { all(_ => false) } else {
    layout(area => all(cells => fits(area.width, grid(..row(cells, true)))))
  }
}
