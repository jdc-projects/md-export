#let doc = json("document.json")
#let options = doc.options
#let size = options.font_size * 1pt
// What the config's design says, if there is one. What it leaves out is as here.
#let design = doc.design
#let of(part, key, default: none) = {
  let part = if type(part) == str { design.at(part, default: (:)) } else { part }
  part.at(key, default: default)
}
// Paper is always light.
#let light(colour) = if colour != none { rgb(if type(colour) == dictionary { colour.light } else { colour }) }
#let colour(part, key, default: none) = {
  let own = light(of(part, key))
  if own == none { default } else { own }
}
#let ink = colour("colours", "text", default: black)
#let line-of(given, width: 0.75pt, paint: luma(200)) = {
  if given == none { return none }
  let width = of(given, "width", default: width / 1pt) * 1pt
  if width > 0pt { stroke(paint: colour(given, "colour", default: colour("colours", "line", default: paint)), thickness: width, cap: "butt") }
}
#let line-colour(usual) = colour("colours", "line", default: usual)
#let look-of(level) = of("headings", str(level), default: (:))
// All but the largest headings start this much further in, in what is otherwise the margin.
#let indent = options.indent * 1pt
#let line-width = options.line * 1pt - indent
// Of the text of a heading.
#let scale-of(level) = {
  let scale = of(look-of(level), "size", default: (1.4, 1.2).at(level - 1, default: 1))
  // A title made for large paper would fill a small page.
  if level == 1 and design.len() > 0 { calc.min(scale, line-width / 9 / size) } else { scale }
}

// Links in it are of the colour of the text there, as their own may be that of the block.
#let on-block(look, body) = {
  show link: set text(fill: light(look.colour)) if "fill" in look and "colour" in look
  body
}

// A picture that nothing is said of is only decoration, which a screen reader leaves out.
#let described(alt, body) = if alt in (none, "") { pdf.artifact(body) } else { body }

#let (language, ..subtags) = if doc.lang == none { ("en",) } else { doc.lang.split("-") }
#let (side, other-side) = if lower(language) in ("ar", "dv", "fa", "he", "ks", "pa", "ps", "sd", "ug", "ur", "yi") { ("right", "left") } else { ("left", "right") }
#set document(title: doc.file_title, author: doc.authors)
#let first-role = {
  let first = doc.root.at("children", default: ()).at(0, default: (:))
  if first.at("type", default: none) == "part" { none } else { first.at("data", default: (:)).at("role", default: none) }
}
// Whether the first page is a cover, which has no header or footer.
#let has-cover = {
  not options.is_whole and first-role == "cover"
}
#let thickness(line) = line.at("width", default: 0.75) * 1pt
// What is in a header or footer. `room` says how much it has.
#let band-at(band, room, is-footer, scale) = {
  set text(size: band.size * size * scale, weight: band.at("weight", default: "regular"), fill: colour(band, "colour", default: colour("colours", "quiet", default: rgb("#59636e"))))
  set par(leading: 0.5em, justify: false)
  let draw-piece(piece) = {
    if "pieces" in piece {
      for (_, value, is-emoji) in piece.pieces { if is-emoji { text(font: "Noto Color Emoji", value) } else { value } }
    }
    else if "page" in piece { if options.is_whole { } else { context str((if piece.page == "number" { counter(page).get() } else { counter(page).final() }).first()) } }
    else {
      let logo = image.with(piece.image.url.trim("asset:", at: start), alt: piece.image.alt)
      context {
        let most = 0.3 * options.line * 1pt * scale
        let own = measure(logo(height: piece.image.height * 1pt * scale))
        let height = own.height * calc.min(1, most / own.width)
        // So that text beside it is at its middle.
        described(piece.image.alt, box(baseline: height / 2 - 0.35em, logo(height: height)))
      }
    }
  }
  let slots = ("left", "middle", "right").map(side => band.at(side, default: ()))
  // Lines of text are beside a logo and not below it.
  let cells = slots.map(slot => {
    let is-logo(piece) = "image" in piece
    if slot.len() > 1 and is-logo(slot.first()) and not slot.slice(1).any(is-logo) {
      let (next, ..others) = slot.slice(1)
      if "pieces" in next { next.pieces.first().at(1) = next.pieces.first().at(1).trim(at: start) }
      let text = (next, ..others).map(draw-piece).join()
      std.grid(columns: (auto, auto), column-gutter: 0.6em, align: horizon, draw-piece(slot.first()), text)
    } else { slot.map(draw-piece).join() }
  })
  context {
    // Each has at least its logo, or what is short, and shares the rest by what it takes.
    let own = cells.map(cell => measure(cell).width / 1pt)
    let least = slots.map(slot => slot.filter(piece => "image" in piece).map(piece => measure(draw-piece(piece)).width / 1pt).sum(default: 0))
    let least = own.zip(least).map(((own, least)) => calc.max(least, calc.min(own, 0.2 * options.line)))
    let has-middle = slots.at(1).len() > 0
    if has-middle {
      let (left, right) = (0, 2).map(at => (own.at(at), least.at(at)))
      (own, least) = (own, least).enumerate().map(((at, all)) => {
        let side = calc.max(left.at(at), right.at(at))
        (side, all.at(1), side)
      })
    }
    let used = if has-middle { (0, 1, 2) } else { (0, 2) }
    let gutter = 1em.to-absolute() / 1pt
    let free = calc.max(0, options.line - gutter * (used.len() - 1) - used.map(at => least.at(at)).sum())
    let wanted = calc.max(0.01, used.map(at => own.at(at) - least.at(at)).sum())
    let columns = used.map(at => (least.at(at) + free * (own.at(at) - least.at(at)) / wanted) * 1pt)
    let aligns = (start, center, end)
    std.grid(columns: columns, column-gutter: 1fr, align: used.map(at => aligns.at(at) + horizon), ..used.map(at => cells.at(at)))
  }
}
#let band-of(band, room, is-footer) = {
  let line = line-of(band.at("line", default: none))
  let gap = 5pt
  block(width: 100%, above: 0pt, below: 0pt, stroke: if line != none { if is-footer { (top: line) } else { (bottom: line) } },
    inset: if line != none { if is-footer { (top: gap) } else { (bottom: gap) } } else { 0pt },
    block(width: 100%, height: room.height * 1pt, context {
      // On small paper, all of it is as small as it has to be.
      let fits(scale) = measure(width: options.line * 1pt, band-at(band, room, is-footer, scale)).height <= room.height * 1pt + 0.5pt
      let scale = (1, 0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3).find(fits)
      std.align(horizon, band-at(band, room, is-footer, if scale == none { 0.2 } else { scale }))
    }))
}
#let on-each-page(body) = context if not (has-cover and here().page() == 1) { body }
#let bar-of(band, edge) = {
  let bar = band.at("bar", default: none)
  if bar != none and thickness(bar) > 0pt { place(edge, rect(width: 100%, height: thickness(bar), stroke: none, fill: colour(bar, "colour", default: ink))) }
}
#let (header, footer) = (doc.header, doc.footer)
#let has-foot = options.is_whole and footer != none and options.bottom.height > 0
#set page(
  background: if header != none or footer != none { on-each-page({
    if header != none { bar-of(header, top) }
    if footer != none { bar-of(footer, bottom) }
  }) },
  ..if header != none { (header-ascent: 0pt) },
  ..if footer != none { (footer-descent: 0pt) },
  header: if header != none and not options.is_whole { on-each-page(block(width: 100%, height: options.top.margin * 1pt,
    place(top, dy: options.top.start * 1pt, pad(..((side): -indent), band-of(header, options.top, false))))) },
)
#set page(
  ..if options.is_whole { (width: options.width * 1pt, height: auto) } else { (paper: options.paper) },
  // A page that ends with its last line ends at the foot of its letters, which leaves out the tails of some.
  margin: {
    let margin = options.margin * 1pt
    // In the margin, as notes are at the end of the page.
    let foot = if has-foot { options.bottom.height * 1pt + 2 * size + 6pt } else { 0pt }
    let all = if options.is_whole { (x: margin, top: calc.max(margin, 0.6 * size), bottom: calc.max(margin, 0.6 * size) + foot) } else { (x: margin, top: options.top.margin * 1pt, bottom: options.bottom.margin * 1pt) }
    if indent > 0pt { (top: all.top, bottom: all.bottom, (side): margin + indent, (other-side): margin) } else { all }
  },
  numbering: if options.page_numbers { "1 / 1" },
  footer: if options.page_numbers {
    // Small enough for the margin.
    on-each-page(context pad(..((side): -indent), align(center, text(size: calc.min(size, 0.5pt * options.margin), box(counter(page).display(both: true))))))
  } else if has-foot {
    block(width: 100%, height: 100%, place(top, dy: 2 * size, pad(..((side): -indent), band-of(doc.footer, options.bottom, true))))
  } else if doc.footer != none and not options.is_whole {
    on-each-page(block(width: 100%, height: options.bottom.margin * 1pt,
      place(bottom, dy: -options.bottom.start * 1pt, pad(..((side): -indent), band-of(doc.footer, options.bottom, true)))))
  },
)
// Without the other embedded fonts, fonts from this computer could draw characters those have. The one for code has letters
// of many languages, but fonts that the config names have better ones.
#let letters = options.fallbacks.map(name => (name: name, covers: regex("[\\p{L}\\p{M}\\p{N}\\p{P}]")))
#let others = ("Libertinus Serif", ..letters, "DejaVu Sans Mono", "Noto Color Emoji", ..options.fallbacks)
#set text(font: (options.font, ..others), size: size)
#set text(lang: lower(language), region: subtags.find(tag => tag.len() == 2), fill: ink)
#let mono = (of(design, "code_font", default: "DejaVu Sans Mono"), ..others)
#show raw: set text(font: mono, size: 0.85em)
// What all spaces in the text are multiplied by.
#let stretch = of(design, "spacing", default: 1)
// The space between lines, and between paragraphs.
#let (leading, spacing) = {
  let height = of("body", "line_height")
  if height == none { height = 1.35 }
  let leading = 1 + (height - 1) * stretch - 0.7 // as letters without a tail are about 0.7 tall
  (leading, leading + of("body", "space", default: 0.55) * stretch)
}
#set par(leading: leading * 1em, spacing: spacing * 1em, justify: of("body", "align") == "justify")
#set raw(tab-size: 4)
#let link-colour = colour("colours", "link", default: rgb("#0550ae"))
#show link: set text(fill: link-colour)
// Typst fails for a label that is not drawn, also while it is only not drawn yet, such as one inside its own link.
#show link: it => if type(it.dest) != label { it } else {
  context {
    let places = query(it.dest)
    if places.len() > 0 { link(places.first().location(), it.body) } else { it.body }
  }
}
#show heading: set block(above: 1.4em * stretch, below: 0.8em * stretch, sticky: true)
#let is-bold(look, default) = if "weight" in look { look.weight == "bold" } else { default }
// How the text of a heading looks, and the block that it is in.
#let letters-of(look, scale) = (:
  ..if "size" in look { (size: scale * size) },
  ..if "weight" in look { (weight: look.weight) },
  ..if "italic" in look { (style: if look.italic { "italic" } else { "normal" }) },
  ..if "colour" in look { (fill: light(look.colour)) },
  ..if "letter_spacing" in look { (tracking: look.letter_spacing * 1em) },
)
// A line of text ends at the foot of its letters here, but in the middle of the space between lines in other formats.
#let around-lines(scale) = 0.25 * scale + leading / 2
#let room-of(look, scale) = {
  let (above, below) = ("line_above", "line_below").map(key => line-of(look.at(key, default: none), paint: ink))
  let fill = light(look.at("fill", default: none))
  (:
    ..if "above" in look { (above: (look.above * stretch + around-lines(scale)) * size) },
    ..if "below" in look { (below: (look.below * stretch + around-lines(scale)) * size) },
    ..if fill != none or above != none or below != none { (
      width: 100%, fill: fill, stroke: (top: above, bottom: below),
      inset: (x: if fill != none { 0.3em + 4pt } else { 0pt }, top: if fill != none { 0.3em + 2pt } else if above != none { 0.4em } else { 0pt },
        bottom: if fill != none { 0.3em + 2pt } else if below != none { 0.3em } else { 0pt }),
    ) },
  )
}
// Whether headings of this level start further out than the text. Typst has no way to take a line from a block again, so
// only those that do not have it from the start.
#let is-out(level) = indent > 0pt and level < 3
#let lined(body) = {
  for level in (1, 2).filter(is-out) {
    body = {
      show heading.where(level: level): set block(..room-of(look-of(level), scale-of(level)))
      body
    }
  }
  body
}
#let heading-font = if "heading_font" in design { (font: (design.heading_font, options.font, ..others)) }
#let with-looks(body) = {
  if design.len() == 0 { return body }
  for level in range(1, 7) {
    let look = look-of(level)
    body = {
      show heading.where(level: level): set text(..heading-font, ..letters-of(look, scale-of(level)))
      show heading.where(level: level): set block(..{
        let room = room-of(look, scale-of(level))
        if is-out(level) { for key in ("above", "below") { if key in room { ((key): room.at(key)) } } } else { room }
      })
      show heading.where(level: level): set align(center) if look.at("align", default: none) == "center"
      show heading.where(level: level): set par(leading: 0.5em, justify: false)
      show heading.where(level: level): it => on-block(look, it)
      body
    }
  }
  body
}
#let quote-indent = {
  let own = of("quotes", "indent")
  if own == none { 10pt } else { own * size }
}
#show quote.where(block: true): it => {
  let look = design.at("quotes", default: (:))
  let bar = look.at("bar", default: none)
  let stroke = if bar == none { 2pt + line-colour(luma(200)) } else { line-of(bar) }
  set text(..letters-of(look, look.at("size", default: 1)))
  block(
    width: 100%, spacing: spacing * 1em,
    inset: ((side): quote-indent, y: 2pt), stroke: if stroke != none { ((side): stroke) },
    { set block(spacing: spacing * 1em); it.body }, // Typst spaces what is in a quote further apart
  )
}
// Typst loses a line of a block that crosses a page if notes make the next page too short to keep two lines together:
// https://github.com/typst/typst/issues/8890. Remove this once that is fixed (#132).
#show block: set text(costs: if doc.notes.len() > 0 { (widow: 0%, orphan: 0%) } else { (:) })
#set table(stroke: 0.5pt + line-colour(luma(200)), inset: 6pt)

// Marks where a piece of text starts in the whole that `fit` is given, from 1. No font has such a feature.
#let starts(at, body) = text(features: (from: at), body)

// Text in pieces of ordinary text and of emoji.
#let in-pieces(pieces) = for (at, value, is-emoji) in pieces {
  if is-emoji { text(font: ("Noto Color Emoji", ..others), starts(at, value)) } else { starts(at, value) }
}

// A column as wide as a word may be less than that by a rounding error.
#let slack = 0.01pt

// Lets those of `words` that are wider than `width` break anywhere. They are the starts and ends in `whole` of what a line
// cannot break otherwise, and `body` draws `whole` in marked pieces of any style. Rules that match words would fail: Typst
// takes at most 512 matches in a paragraph or block of code.
#let fit(width, (whole, words), body, scale: 1) = if words.len() == 0 { body } else { context {
  // No character is wider, even in bold.
  let most = width / (1.4 * scale * text.size.to-absolute())
  // An estimate, for those in several styles.
  let is-wide(start, end) = {
    let word = whole.slice(start - 1, end - 1)
    (word, strong(word), raw(word)).any(body => measure(starts(0, body)).width * scale > width + slack)
  }
  let words = words.filter(((start, end)) => end - start > most).map(((start, end)) => (start, end, is-wide(start, end)))
  if words.len() == 0 { return body }
  show text: it => context {
    let from = text.features.at("from", default: 0)
    let to = from + it.text.len()
    let is-wide((start, end, is-wide)) = {
      if start < from or end > to { is-wide } else { measure(starts(0, it.text.slice(start - from, end - from))).width > width + slack }
    }
    let wide = if from == 0 { () } else { words.filter(((start, end, _)) => start < to and end > from).filter(is-wide) }
    if wide.len() == 0 { return it }
    // The rule applies to its own result too, so that has no place.
    starts(0, {
      let done = 0
      for (start, end, _) in wide {
        let (start, last) = (calc.max(start, from) - from, calc.min(end, to) - from)
        it.text.slice(done, start)
        // An empty box lets a line break. Unlike a zero-width space, it is not copied with the text.
        it.text.slice(start, last).clusters().join(box())
        if end > to { box() }
        done = last
      }
      it.text.slice(done)
    })
  }
  body
} }
#let fit-text(width, text) = fit(width, text, in-pieces(text.pieces))

// Highlighted code is a piece for each colour.
#let fit-line(width, line, lines) = {
  if line.text.len() < 8 { return line }
  // One that is not known may break anywhere.
  let text = lines.at(line.text, default: (whole: line.text, words: ((1, line.text.len() + 1),)))
  let length(body) = {
    let fields = body.fields()
    if "text" in fields { body.text.len() }
    else if "child" in fields { length(body.child) }
    else { fields.at("children", default: ()).map(length).sum(default: 0) }
  }
  let pieces = line.body.fields().at("children", default: (line.body,))
  if pieces.map(length).sum(default: 0) != line.text.len() { return line }
  let at = 1
  fit(width, text, for piece in pieces {
    starts(at, piece)
    at += length(piece)
  })
}

#let data-of(node, key) = node.at("data", default: (:)).at(key, default: none)

// Ends words of the other direction, or a number after them would be placed as if it were one of them.
// The languages are those that Typst writes from the right, which it does not tell.
#let way-mark() = context if text.lang in ("ar", "dv", "fa", "he", "ks", "pa", "ps", "sd", "ug", "ur", "yi") { "\u{200f}" } else { "\u{200e}" }

#let colour-of(look, key) = {
  let own = look.at(key, default: none)
  if own == none { return none }
  let tone = if type(own) == dictionary { own.light } else { own }
  (text: ink, quiet: colour("colours", "quiet", default: rgb("#59636e")), link: link-colour, line: line-colour(luma(200))).at(tone, default: none)
  if tone.starts-with("#") { rgb(tone) }
}

// How large an image is by itself. A pixel is 0.75pt, as in a browser. Typst does the same for an SVG, but lets other images
// say how large theirs are. As it may also turn them, only the sum of the sides is sure to be that of the file.
#let natural(url, drawn) = {
  let sides = doc.sides.at(url, default: none)
  let scale = if sides != none { sides * 0.75pt / (drawn.width + drawn.height) } else { 1 }
  (width: scale * drawn.width, height: scale * drawn.height)
}

// How large the document wants an image to be.
#let wanted(node, own, space) = {
  let data = node.at("data", default: (:))
  let width = data.at("width", default: none)
  let width = if type(width) == dictionary { width.percent / 100 * space } else if width != none { width * 0.75pt }
  let height = data.at("height", default: none)
  let height = if height != none { height * 0.75pt }
  if width == none and height == none { (own.width, own.height) }
  else if height == none { (width, width / own.width * own.height) }
  else if width == none { (height / own.height * own.width, height) }
  else { (width, height) }
}

// Never wider than the page, nor so tall that a heading cannot fit above.
#let picture(node, width: 0pt) = described(node.alt, {
  let show-at = image.with(node.url.trim("asset:", at: start), alt: node.alt, width: auto)
  let inline = doc.inline.at(node.url, default: none)
  if inline != none {
    context {
      let width = if image.width == auto { width } else { calc.min(width, image.width) } // a cell of a table sets it
      let own = measure(show-at(height: inline.height * 1em))
      let scale = calc.min(1, width / own.width, 0.85 * options.height * 1pt / own.height)
      box(baseline: scale * inline.depth * 1em, show-at(height: scale * inline.height * 1em))
    }
  }
  else {
    layout(area => {
      let own = natural(node.url, measure(show-at()))
      let (width, height) = wanted(node, own, area.width)
      let scale = calc.min(1, area.width / width, 0.85 * options.height * 1pt / height)
      show-at(width: scale * width, height: scale * height, fit: "stretch")
    })
  }
})

#let has-picture(node) = node.type == "image" or node.at("children", default: ()).any(has-picture)

#let checkbox(checked) = figure(alt: if checked { "Done" } else { "Not done" }, box(
  width: 0.75em, height: 0.75em, stroke: 0.6pt, radius: 1.5pt, baseline: 0.05em,
  if checked { place(center + horizon, curve(
    stroke: 0.9pt, curve.move((0em, 0.2em)), curve.line((0.17em, 0.37em)), curve.line((0.45em, 0em)),
  )) },
))

#let side-of(node) = {
  let side = node.at("data", default: (:)).at("align", default: "")
  (left: left, center: center, right: right).at(side, default: none)
}
#let aligned(node, body) = {
  let side = side-of(node)
  if side == none { body } else { align(side, { set par(justify: false); body }) }
}

// A highlight, unlike a box, can go on in the next line. One that may have to break has no line around it, as each of its
// pieces would.
#let key(body, is-long: false) = {
  h(0.25em)
  highlight(
    fill: luma(246), stroke: if not is-long { 0.5pt + luma(180) }, radius: 2pt, extent: if is-long { 0pt } else { 0.2em }, top-edge: 0.95em, bottom-edge: -0.3em,
    text(font: mono, size: 0.8em, body),
  )
  h(0.25em)
}
// What has a light background of its own is as readable in a heading on a block of colour as elsewhere.
#let on-light(body) = if design.len() == 0 { body } else { text(fill: ink, body) }
#let styled(node, body) = {
  for style in node.at("data", default: (:)).at("style", default: ()).rev() {
    // Not the font's own letters, as it lacks some in bold.
    body = if style == "sub" { sub(typographic: false, body) }
    else if style == "sup" { super(typographic: false, body) }
    else if style == "kbd" { key(on-light(body), is-long: node.value.len() > 40) }
    else { highlight(fill: rgb("#fff3a8"), on-light(body)) }
  }
  let look = data-of(node, "look")
  if look == none { return body }
  let (colour, fill) = ("colour", "fill").map(key => colour-of(look, key))
  // It is drawn in pieces, such as one for each font, so none may reach over another. Its ends are spaces without a break.
  if fill != none {
    let part = highlight.with(fill: fill, extent: 0pt, top-edge: 0.95em, bottom-edge: -0.3em)
    let end(side) = part(radius: ((side): 2pt), "\u{202f}")
    body = { end("left"); part(extent: 0.06em, body); end("right") } // or a line would show between them
  }
  if colour != none { body = text(fill: colour, body) }
  let scale = look.at("size", default: none)
  if scale != none { text(size: scale * 1em, body) } else { body }
}
// How large the largest text in it is, of that around it.
#let largest(node) = {
  let look = data-of(node, "look")
  let own = if look == none { none } else { look.at("size", default: none) }
  calc.max(1, if own == none { 1 } else { own }, ..node.at("children", default: ()).map(largest))
}

// How large the smallest text in it is, if there is any.
#let smallest(node) = {
  if node.type in ("text", "inlineCode") {
    let look = data-of(node, "look")
    let own = if look != none { look.at("size", default: none) }
    return if own == none { 1 } else { own }
  }
  let sizes = node.at("children", default: ()).map(smallest).filter(size => size != none)
  if sizes.len() > 0 { calc.min(..sizes) }
}
// Lines of nothing but large text are further apart, and further from what is below.
#let spaced(node, body) = {
  let scale = smallest(node)
  if scale == none or scale <= 1 { body } else { set par(leading: leading * 1em * scale, spacing: (spacing - 0.25) * 1em + 0.25em * scale); body }
}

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
    if own != none { stroke.rest = own }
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
    for child in node.at("children", default: ()) { draw(child, width: width - 20pt) }
  })
}
// Keeps on one page what fits there. Typst cuts off what cannot break and is longer, so that has to be measured. What is in
// it is whole then too, and is not measured again.
#let whole(body) = { set block(breakable: false); body }
#let fits(width, body) = measure(width: width, body).height < 0.9 * options.height * 1pt
#let grouped(node, style, body) = {
  let drawn = block(width: 100%, ..style, body)
  if data-of(node, "group") == none or options.is_whole { return drawn }
  // Typst fails to write the PDF if a title goes on to the next page, and that has a footnote.
  if data-of(node, "role") == "title" {
    // Large letters on small paper could fill the page, so these are smaller then.
    let at(scale) = { show heading: set text(size: scale * scale-of(1) * size); whole(drawn) }
    let is-low(it) = measure(width: line-width + indent, it).height < 0.5 * options.height * 1pt
    return context {
      let scale = (1, 0.8, 0.65, 0.5, 0.35).find(scale => is-low(at(scale)))
      if scale != none { at(scale) } else { drawn }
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
// Close to its caption. Both are on one page, but for what is longer than that, which would leave the page before it empty.
#show figure.where(kind: "captioned"): set block(breakable: true)
#show figure.where(kind: "captioned"): it => {
  let part = block.with(width: 100%, spacing: 0.6em)
  set align(start)
  if it.caption.position == top { part(sticky: true, it.caption); part(it.body) } else {
    layout(area => { part(sticky: fits(area.width, it.body), it.body); part(it.caption) })
  }
}
#show figure.caption: it => it.body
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

// Where links can lead, other than headings.
#let anchor(node, key: "place") = if node.at(key, default: none) != none [#metadata(none)#label(node.at(key))]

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

#let is-combined = doc.root.at("children", default: ()).any(node => node.type == "part")

#let note-label(name) = label("note:" + name) // no heading has a colon

// The next three take `draw` instead of being inside it: Typst hashes all that a function holds, so making them for each
// node would hash `doc` each time.

// A paragraph of its own would start on a new line, below the marker.
#let beside(item, draw: none, width: line-width) = {
  anchor(item)
  for (index, child) in item.at("children", default: ()).enumerate() {
    if index == 0 and child.type == "paragraph" {
      aligned(child, fit(width, child.text, { anchor(child); for part in child.children { draw(part) } }, scale: largest(child)))
      if item.children.len() > 1 and item.children.at(1).type != "list" { parbreak() }
    } else { draw(child) }
  }
}
#let draw-note(name, draw) = {
  let note = doc.notes.at(name)
  // `context` keeps the note out of the bookmark of a heading.
  context [#footnote(beside(note, draw: draw))#note-label(name)]
}
// Without a number in the text, for notes that only other notes or the header of a table refer to.
#let draw-unseen(names, draw) = {
  show super: none
  for name in names { draw-note(name, draw) }
}

// `width` is at most that of a line where the node is, and `is-inside` is whether it is right in an item of a list.
#let table-line(key, usual) = {
  let own = of("tables", key)
  if own == none { usual } else { line-of(own) }
}
// The lines and backgrounds of a table. The one below the last row is drawn with it, as a cell does not know which that is.
#let table-look(has-header) = {
  let lines = of("tables", "lines")
  let header = if has-header { of("tables", "header", default: (:)) } else { (:) }
  let edge = table-line("line", 0.75pt + line-colour(luma(200)))
  let below = line-of(header.at("line", default: none))
  let (head, stripe) = (light(header.at("fill", default: none)), colour("tables", "stripes"))
  let back(y) = if y == 0 and head != none { head } else if calc.even(y + int(not has-header)) and y > 0 { stripe }
  (:
    ..if lines != none or of("tables", "line") != none or below != none or head != none or stripe != none { (stroke: (x, y) => {
      if lines == "all" or lines == none { (rest: if lines == none { table-line("line", 0.5pt + line-colour(luma(200))) } else { edge }) }
      if lines == "rows" { (bottom: edge) }
      if lines == "ends" and y == 0 { (top: edge) }
      if y == 0 and below != none { (bottom: below) }
      // Some programs show a seam between two cells of one colour.
      if x > 0 and lines not in (none, "all") and back(y) != none { (left: 0.5pt + back(y)) }
    }) },
    ..if head != none or stripe != none { (fill: (_, y) => back(y)) },
  )
}
// The widths of columns that together are as wide as the page, by the longest text in each. Those of a table with more in it
// are left to Typst, which then makes it as wide by itself.
#let full-columns(rows, count, width) = {
  if of("tables", "width") != "full" { return count }
  let own = range(count).map(index => {
    let texts = rows.map(row => row.children.at(index, default: (text: (whole: ""))).text.whole)
    let longest = texts.fold("", (longest, text) => if text.len() > longest.len() { text } else { longest })
    measure(strong(longest)).width + 13pt
  })
  let rest = width - own.sum()
  if rest < 0pt { return count }
  own.map(own => (own + rest / count) / 1pt * 1fr)
}

#let draw(node, width: line-width, is-inside: false) = {
  let kind = node.type
  let inner(narrower: 0pt) = for child in node.at("children", default: ()) { draw(child, width: width - narrower) }
  if data-of(node, "newPage") == true and not options.is_whole { pagebreak(weak: true) }
  let space = data-of(node, "space")
  // On low paper, a cover starts higher up, to be one page.
  let most = if data-of(node, "role") == "cover" { calc.max(0pt, 0.3 * (options.height * 1pt - 200pt)) } else { 100000pt }
  if space != none { v(calc.min(space * size, most)) }
  if kind != "paragraph" { anchor(node) }
  if kind == "text" and data-of(node, "filler") == true and not options.is_whole { [ ]; way-mark(); box(width: 1fr, repeat(gap: 0.15em)[.]); [ ] }
  else if kind == "text" {
    // A key has a line around each of its pieces, so it is one.
    let is-whole = "pieces" not in node or "kbd" in node.at("data", default: (:)).at("style", default: ())
    styled(node, if is-whole { starts(node.at("from", default: 0), node.value) } else { in-pieces(node.pieces) })
  }
  else if kind == "paragraph" {
    if node.children.len() == 1 and node.children.first().type == "image" {
      let picture = { anchor(node); anchor(node.children.first()); picture(node.children.first(), width: width) }
      if node.children.first().url in doc.inline and side-of(node) == none { align(center, block(picture)) } // a formula of its own
      else { aligned(node, block(picture)) }
    }
    else { aligned(node, spaced(node, par(fit(width, node.text, { anchor(node); inner() }, scale: largest(node))))) }
  }
  else if kind == "heading" {
    // Inside the heading, `fit` would keep the text out of its bookmark.
    aligned(node, spaced(node, fit(width, node.text, [#heading(level: node.depth, inner())#label(node.id)], scale: calc.max(1.4, scale-of(node.depth)) * largest(node))))
  }
  else if kind == "emphasis" { emph(inner()) }
  else if kind == "strong" { strong(inner()) }
  else if kind == "delete" { strike(inner()) }
  else if kind == "span" { inner() }
  else if kind == "inlineCode" {
    let is-key = "kbd" in node.at("data", default: (:)).at("style", default: ())
    styled(node, starts(node.at("from", default: 0), if is-key { node.value } else { raw(node.value) }))
  }
  else if kind == "code" {
    let code = raw(node.value, lang: node.lang, block: true, theme: bytes(options.code_colours))
    let (fill, code) = if options.dark_code { (rgb("#0d1117"), text(fill: rgb("#e6edf3"), code)) }
    else { (colour("code", "fill", default: luma(246)), code) }
    let lines = node.lines
    show raw.line: it => fit-line(width - 16pt, it, lines)
    let edge = line-of(of("code", "line", default: (:)))
    let border = of("code", "border")
    let stroke = if border == "all" { edge } else if border == "ends" { (y: edge) }
    set par(leading: 0.65em, justify: false)
    block(fill: fill, stroke: stroke, inset: 8pt, radius: of("code", "radius", default: 3) * 1pt, width: 100%, { code; anchor(node, key: "end") })
  }
  else if kind == "break" { [ ]; linebreak() }
  else if kind == "thematicBreak" { line(length: 100%, stroke: 0.5pt + line-colour(luma(180))) }
  else if kind == "blockquote" {
    quote(block: true, inner(narrower: quote-indent))
  }
  else if kind == "containerDirective" {
    let mark = data-of(node, "marker")
    if data-of(node, "columns") != none { block(width: 100%, beside-each-other(node, width, draw)) }
    else if mark == none { boxed(node, width, draw) }
    else if mark == "" {
      let title = node.at("title", default: none)
      grouped(node, if is-captioned(node) { (below: 1.5em * spacing) } else { (:) }, if is-captioned(node) { captioned(node, width, draw) } else { if title != none { block(sticky: true, fit-text(width, title)) }; inner() })
    }
    else { marked(node, mark, width, draw) }
  }
  else if kind == "link" and data-of(node, "page") == true and node.target != none and not options.is_whole {
    let to = label(node.target)
    link(to, context {
      let places = query(to)
      if places.len() > 0 { str(counter(page).at(places.first().location()).first()) }
    })
  }
  else if kind == "link" {
    if node.target != none { link(label(node.target), inner()) } else { link(node.url, inner()) }
  }
  else if kind == "image" { box(picture(node, width: width)) }
  else if kind == "list" and data-of(node, "role") == "contents" {
    let _ = node.data.remove("role")
    show link: set text(fill: ink)
    draw(node, width: width, is-inside: is-inside)
  }
  else if kind == "list" {
    let tasks = node.children.all(item => item.checked != none)
    let mark = data-of(node, "marker")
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
    let cell(node, before: none) = {
      let body = { before; anchor(node); for child in node.at("children", default: ()) { draw(child) } }
      aligned(node, layout(area => {
        set image(width: area.width)
        fit(area.width, node.text, body)
      }))
    }
    let cells(row) = {
      let (first, ..others) = row.children
      (cell(first, before: anchor(row)), ..others.map(cell))
    }
    let has-header = not node.at("data", default: (:)).at("headless", default: false)
    let (head, ..rows) = node.children
    let head = cells(head)
    let columns = head.len()
    // A picture may take 85% of a page.
    let most = if rows.any(has-picture) { 0.1 } else { 0.4 }
    let header() = {
      let height = calc.max(..head.map(cell => measure(block(width: width / columns, cell)).height)) / (options.height * 1pt)
      // Typst cuts off a header longer than a page.
      if not has-header or height > 0.9 { head } else { (table.header(repeat: height < most, ..head),) }
    }
    let head-colour = colour(of("tables", "header", default: (:)), "colour", default: ink)
    show table.cell.where(y: 0): it => if has-header { set text(fill: head-colour); on-block(of("tables", "header", default: (:)), strong(it)) } else { it }
    set par(justify: false)
    let place(body) = if side-of(node) == none and of("tables", "align") == "center" { align(center, body) } else { aligned(node, body) }
    let end = if of("tables", "lines") == "ends" { (table.hline(stroke: table-line("line", 0.75pt + line-colour(luma(200)))),) } else { () }
    place(context table(
      columns: if node.children.any(has-picture) { columns } else { full-columns(node.children, columns, width) },
      ..table-look(has-header),
      align: node.align.map(side => if side == "right" { right } else if side == "center" { center } else if side == "left" { left } else { start }),
      ..header(),
      ..rows.map(cells).flatten(),
      ..end,
    ))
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
    for child in node.at("children", default: ()) {
      if child.type == "heading" and is-out(child.depth) {
        // Only here, as one in a box is not.
        show heading: it => block(width: 100%, sticky: true,
          pad(..((side): -indent), block(width: 100%, ..room-of(look-of(it.level), scale-of(it.level)), above: 0pt, below: 0pt, on-block(look-of(it.level), it.body))))
        draw(child, width: width + indent)
      }
      else if lead != none and before == 1 and child.type == "paragraph" {
        set text(size: lead.at("size", default: 1) * size, fill: colour(lead, "colour", default: ink))
        draw(child, width: width)
      }
      else if child.type == "part" { draw(child, width: width) }
      else { lined(draw(child, width: width)) }
      before = if child.type == "heading" { child.depth }
    }
  }
}
#let front = {
  if doc.title != none and first-role not in ("cover", "title") {
    // As the title of a document of its own.
    let look = look-of(1)
    let place = if look.at("align", default: none) == "center" { center } else { start }
    let title = {
      set par(leading: 0.5em, justify: false) if design.len() > 0
      set text(size: 1.8em, weight: "bold")
      set text(..heading-font, ..letters-of(look, scale-of(1)))
      block(width: 100%, ..room-of(look, scale-of(1)), above: 0pt, below: 0pt, align(place, fit-text(line-width, doc.drawn_title)))
    }
    block(..if design.len() > 0 { (width: 100%) }, below: 1.5em, pad(..((side): -indent), title))
  }
}
#if options.is_whole and doc.header != none and options.top.height > 0 {
  block(width: 100%, below: 1.5em, pad(..((side): -indent), band-of(doc.header, options.top, false)))
}
#let (before, rest) = {
  let children = doc.root.at("children", default: ())
  // A cover comes before the title of the contents, and may have the contents start on a new page.
  let at = if is-combined and first-role in ("cover", "title") { children.position(node => data-of(node, "role") == "contents") }
  if at == none { ((), children) } else { (children.slice(0, at), children.slice(at)) }
}
#if is-combined {
  front
  with-looks(draw((..doc.root, children: before)))
  // Only the title, in the language of the document, as there is nothing like this.
  if rest.any(node => data-of(node, "role") == "contents") {
    if data-of(rest.first(), "newPage") == true and not options.is_whole { pagebreak(weak: true) }
    outline(target: metadata.where(value: "nothing"))
  }
}
#with-looks(draw((..doc.root, children: rest.enumerate().map(((index, node)) => {
  // It is where it has to be already.
  if index == 0 and before.len() > 0 { let _ = node.data.remove("newPage", default: none) }
  node
}))))
