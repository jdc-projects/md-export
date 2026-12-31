#import "design.typ": *

// A picture that nothing is said of is only decoration, which a screen reader leaves out.
#let described(alt, body) = if alt in (none, "") { pdf.artifact(body) } else { body }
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
