// The page, and the rules for all that is on it.
#import "design.typ": *
#import "headings.typ": *
#import "running.typ": *
#import "words.typ": *
#import "boxes.typ": *
#import "tables.typ": cell-inset
#import "draw.typ": draw

#set document(title: doc.file_title, author: doc.authors)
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
#set text(font: (options.font, ..others), size: size)
#set text(dir: if doc.is_reversed { rtl } else { ltr }, lang: lower(language), region: subtags.find(tag => tag.len() == 2), fill: ink)
#show raw: set text(dir: ltr, font: mono, size: 0.85em)
#set par(leading: leading * 1em, spacing: spacing * 1em, justify: of("body", "align") == "justify")
#set raw(tab-size: 4)
#show link: set text(fill: link-colour)
// Typst fails for a label that is not drawn, also while it is only not drawn yet, such as one inside its own link.
#show link: it => if type(it.dest) != label { it } else {
  context {
    let places = query(it.dest)
    if places.len() > 0 { link(places.first().location(), it.body) } else { it.body }
  }
}
#show heading: set block(above: 1.4em * stretch, below: 0.8em * stretch, sticky: true)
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
#set table(stroke: 0.5pt + line-colour(luma(200)), inset: cell-inset)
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
#let is-combined = doc.root.at("children", default: ()).any(node => node.type == "part")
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
  let at = if is-combined and first-role in ("cover", "title", "subtitle") { children.position(node => data-of(node, "role") == "contents") }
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
