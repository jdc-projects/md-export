#import "design.typ": *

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
