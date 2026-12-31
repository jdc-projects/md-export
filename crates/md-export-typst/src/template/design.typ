// The document, and what the config's design says of it.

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
// Of the page here, which may be turned. These need a context.
#let page-line() = if page.flipped { options.turned.line } else { options.line }
#let page-height() = (if page.flipped { options.turned.height } else { options.height }) * 1pt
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
#let (language, ..subtags) = if doc.lang == none { ("en",) } else { doc.lang.split("-") }
#let (side, other-side) = if lower(language) in ("ar", "dv", "fa", "he", "ks", "pa", "ps", "sd", "ug", "ur", "yi") { ("right", "left") } else { ("left", "right") }
// Without the other embedded fonts, fonts from this computer could draw characters those have. The one for code has letters
// of many languages, but fonts that the config names have better ones.
#let letters = options.fallbacks.map(name => (name: name, covers: regex("[\\p{L}\\p{M}\\p{N}\\p{P}]")))
#let others = ("Libertinus Serif", ..letters, "DejaVu Sans Mono", "Noto Color Emoji", ..options.fallbacks)
#let mono = (of(design, "code_font", default: "DejaVu Sans Mono"), ..others)
// What all spaces in the text are multiplied by.
#let stretch = of(design, "spacing", default: 1)
// The space between lines, and between paragraphs.
#let (leading, spacing) = {
  let height = of("body", "line_height")
  if height == none { height = 1.35 }
  let leading = 1 + (height - 1) * stretch - 0.7 // as letters without a tail are about 0.7 tall
  (leading, leading + of("body", "space", default: 0.55) * stretch)
}
#let link-colour = colour("colours", "link", default: rgb("#0550ae"))
#let quote-indent = {
  let own = of("quotes", "indent")
  if own == none { 10pt } else { own * size }
}
// A space that the design may set, of the size of the text around it.
#let space-of(part, key, usual) = of(part, key, default: usual) * stretch * size
#let data-of(node, key) = node.at("data", default: (:)).at(key, default: none)
#let colour-of(look, key) = {
  let own = look.at(key, default: none)
  if own == none { return none }
  let tone = if type(own) == dictionary { own.light } else { own }
  (text: ink, quiet: colour("colours", "quiet", default: rgb("#59636e")), link: link-colour, line: line-colour(luma(200))).at(tone, default: none)
  if tone.starts-with("#") { rgb(tone) }
}
