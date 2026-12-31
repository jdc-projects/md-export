// How headings look.
#import "design.typ": *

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
