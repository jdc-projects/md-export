// Text, and what has to fit.
#import "design.typ": *

// Marks where a piece of text starts in the whole that `fit` is given, from 1. No font has such a feature.
#let starts(at, body) = text(features: (from: at), body)
// Text in a font of its own, upright as that may lack it in italics. What is emphasised has the other style than it is given.
#let in-font(font, body, is-italic: false) = {
  if font == none { body } else { text(font: (font, ..others), style: if is-italic { "italic" } else { "normal" }, body) }
}
#let in-pieces(pieces, is-italic: false) = for (at, value, font) in pieces { in-font(font, starts(at, value), is-italic: is-italic) }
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

// Some of a line of code that has one look.
#let code-piece(piece) = {
  let body = in-font(piece.at("font", default: none), text(piece.text), is-italic: piece.italic)
  if piece.colour != none { body = text(fill: rgb(piece.colour), body) }
  if piece.bold { body = strong(body) }
  if piece.underline { body = underline(body) }
  if piece.italic { body = emph(body) }
  body
}

#let fit-line(width, line, lines, pieces) = {
  // Rather without colours than without words.
  if pieces == none or pieces.map(piece => piece.text.len()).sum(default: 0) != line.text.len() { return line }
  if line.text.len() < 8 { return pieces.map(code-piece).join() }
  // One that is not known may break anywhere.
  let text = lines.at(line.text, default: (whole: line.text, words: ((1, line.text.len() + 1),)))
  let at = 1
  fit(width, text, for piece in pieces {
    starts(at, code-piece(piece))
    at += piece.text.len()
  })
}

// Ends words of the other direction, or a number after them would be placed as if it were one of them.
// The languages are those that Typst writes from the right, which it does not tell.
#let way-mark() = context if text.lang in ("ar", "dv", "fa", "he", "ks", "pa", "ps", "sd", "ug", "ur", "yi") { "\u{200f}" } else { "\u{200e}" }
#let side-of(node) = {
  let side = node.at("data", default: (:)).at("align", default: "")
  (left: left, center: center, right: right).at(side, default: none)
}
#let aligned(node, body) = {
  let side = side-of(node)
  if side == none { body } else { align(side, { set par(justify: false); body }) }
}
// A highlight, unlike a box, can go on in the next line. One that may have to break, or has several fonts, has no
// line around it, as each of its pieces would.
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
    else if style == "kbd" { key(on-light(body), is-long: node.value.len() > 40 or node.at("pieces", default: ()).len() > 1) }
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
#let largest(node) = if not doc.has_sizes { 1 } else {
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
  let scale = if doc.has_sizes { smallest(node) }
  if scale == none or scale <= 1 { body } else { set par(leading: leading * 1em * scale, spacing: (spacing - 0.25) * 1em + 0.25em * scale); body }
}
// Where links can lead, other than headings.
#let anchor(node, key: "place") = if node.at(key, default: none) != none [#metadata(none)#label(node.at(key))]
