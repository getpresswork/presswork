#let book(body) = {
  set page(
    paper: "uk-book-b",
    margin: (inside: 19mm, outside: 22mm, top: 24mm, bottom: 27mm),
    numbering: "1",
  )
  set text(font: "Libertinus Serif", size: 11pt, lang: "en", region: "GB")
  set par(justify: true, leading: 0.62em, spacing: 0.62em, first-line-indent: 1.2em)
  set heading(numbering: none)
  show heading.where(level: 1): title => {
    pagebreak(weak: true)
    v(16mm)
    if title.numbering != none {
      let number = counter(heading).display("I")
      align(center, text(size: 10pt, weight: "regular", tracking: 0.08em, upper[Lecture #number]))
      v(3mm)
    }
    align(center, text(size: 20pt, weight: "regular", title.body))
    v(9mm)
  }
  body
}
