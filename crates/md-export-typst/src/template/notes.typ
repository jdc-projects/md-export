// Footnotes.
#import "design.typ": *
#import "words.typ": *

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
