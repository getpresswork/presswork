#set document(title: "The Decline and Fall of the Roman Empire", author: "Edward Gibbon")
#set page(paper: "uk-book-b", margin: (inside: 19mm, outside: 22mm, top: 24mm, bottom: 27mm), numbering: "1")
#set text(font: "Libertinus Serif", size: 11pt, lang: "en")
#set par(justify: true, leading: 0.62em, spacing: 0.62em, first-line-indent: 1.2em)
#set heading(numbering: (..n) => if n.pos().len() == 1 [Chapter #numbering("I", ..n)])
#show footnote.entry: set text(size: 8.5pt)
#show heading.where(level: 1): it => {
  pagebreak(weak: true)
  v(16mm)
  align(center, text(size: 10pt, weight: "regular", counter(heading).display()))
  v(3mm)
  align(center, text(size: 18pt, weight: "regular", par(justify: false, it.body)))
  v(6mm)
}
#show heading.where(level: 2): it => { v(3mm); align(center, text(size: 11pt, style: "italic", weight: "regular", par(justify: false, it.body))); v(3mm) }

#outline(depth: 1)
