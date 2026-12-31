#import "design.typ": *
#import "words.typ": largest

#let cell-inset = 6pt
#let inline = ("text", "emphasis", "strong", "delete", "span", "inlineCode", "link", "break", "footnoteReference")
// Whether, where it is called, all that is in a cell surely fits in its column, as each of its words is narrow. No character is wider than 1.4 times
// the size of its text, even in bold.
#let is-narrow(node, column) = {
  let size = text.size.to-absolute() // larger in some quotes
  let longest = node.text.words.fold(0, (most, (start, end)) => calc.max(most, end - start))
  let is-inline = node.at("children", default: ()).all(child => child.type in inline)
  is-inline and longest * 1.4 * largest(node) * size <= column - 2 * cell-inset - 1pt
}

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

// How wide each column would be on one line, by the longest text in it.
#let full-width(rows, count) = range(count).map(index => {
  let texts = rows.map(row => row.children.at(index, default: (text: (whole: ""))).text.whole)
  let longest = texts.fold("", (longest, text) => if text.len() > longest.len() { text } else { longest })
  measure(strong(longest)).width + 2 * cell-inset + 1pt
})

// The widths of columns that together are as wide as the page. Those of a table with more in it are left to Typst, which then
// makes it as wide by itself, so there are none.
#let full-columns(rows, count, width) = {
  if of("tables", "width") != "full" { return none }
  let own = full-width(rows, count)
  let rest = width - own.sum()
  if rest < 0pt { return none }
  own.map(own => own + rest / count)
}

// The widths that Typst gives columns, about: those that need less than their share have what they need, and others the rest.
#let shared-columns(rows, count, width) = {
  let own = full-width(rows, count)
  let share = width / count
  for _ in range(count) {
    let narrow = own.filter(own => own <= share)
    if narrow.len() == count { break }
    share = (width - narrow.sum(default: 0pt)) / (count - narrow.len())
  }
  own.map(own => calc.min(own, share))
}
