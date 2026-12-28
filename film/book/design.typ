#let title = "The Chemical History of a Candle"

#let spaced(body) = text(tracking: 0.08em, upper(body))

/// The running head of a page. The first pages of the book and the first page
/// of a lecture have none.
#let running-head = context {
  let place = here().page()
  let openings = query(heading.where(level: 1))
  if openings.any(opening => opening.location().page() == place) { return }
  let before = openings.filter(opening => {
    opening.numbering != none and opening.location().page() < place
  })
  if before.len() == 0 { return }
  set text(size: 9pt, style: "italic")
  let folio = text(style: "normal", counter(page).display())
  if calc.even(place) [#folio #h(1fr) #title] else [#before.last().body #h(1fr) #folio]
}

/// The number of a page stands at its foot only below the title of a lecture.
#let folio-at-foot = context {
  let place = here().page()
  let openings = query(heading.where(level: 1))
  if openings.any(opening => opening.location().page() == place) {
    align(center, text(size: 9pt, counter(page).display()))
  }
}

#let book(body) = {
  set page(header: running-head, footer: folio-at-foot)
  set footnote.entry(separator: line(length: 18mm, stroke: 0.4pt))
  show footnote.entry: set text(size: 8.5pt)
  set figure(gap: 3mm)
  show figure: set block(above: 5mm, below: 5mm)
  show figure.caption: set text(size: 9pt)
  show figure.where(kind: image): set figure(supplement: [Fig.])
  show figure.caption.where(kind: image): it => [#it.supplement #it.counter.display().]
  show figure.where(kind: table): set figure.caption(position: top)
  show figure.where(kind: table): set figure.caption(separator: [. ])
  set table(stroke: none, inset: (x: 2mm, y: 1.2mm))
  show heading.where(level: 1): opening => {
    pagebreak(weak: true)
    v(16mm)
    if opening.numbering != none {
      align(center, text(size: 10pt, weight: "regular", spaced[Lecture #counter(heading).display("I")]))
      v(3mm)
    }
    align(center, text(size: 20pt, weight: "regular", opening.body))
    v(4mm, weak: true)
  }
  show outline.entry: set block(above: 3mm)
  show outline: set heading(numbering: none)
  body
}

#let plates = yaml("plates.yml")

/// An engraving of the old edition. The page shows only its number, as in that
/// edition, and the structure of the document shows its words.
#let plate(number) = {
  let file = "figures/fig-" + if number < 10 { "0" } + str(number) + ".png"
  let words = plates.at(number - 1)
  figure(image(file, alt: words), supplement: [Fig.], caption: words)
}

/// The subjects of a lecture, below its title.
#let subjects(body) = context {
  if target() == "html" { return emph(body) }
  align(center, block(width: 96%, text(size: 10pt, style: "italic", par(justify: false, body))))
  v(9mm)
}

/// The space and the place of a part on a page. An e-book has none of them.
#let on-page(body) = context if target() == "paged" { body }
#let at-right(body) = context if target() == "html" { body } else { align(right, body) }

#let lectures(body) = {
  set heading(numbering: "I")
  body
}
