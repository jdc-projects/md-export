// Headers and footers.
#import "design.typ": *
#import "pictures.typ": described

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
