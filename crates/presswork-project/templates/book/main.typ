#set document(title: [PROJECT TITLE])
#set page(
  paper: "a5",
  margin: (inside: 2.2cm, outside: 1.6cm, top: 2cm, bottom: 2.2cm),
  numbering: "1",
)
#set text(font: "Libertinus Serif", size: 10.5pt, lang: "en")
#set par(justify: true, first-line-indent: 1.2em, spacing: 0.65em)
#show heading: set par(justify: false)

// Each chapter starts on a right page, with space above its title.
#show heading.where(level: 1): it => {
  pagebreak(weak: true, to: "odd")
  v(3cm)
  block(below: 1.2cm, text(size: 20pt, it.body))
}

#page(numbering: none, align(center + horizon)[
  #set par(justify: false)
  #text(size: 26pt)[PROJECT TITLE]

  Your name
])

#outline(title: [Contents])

#include "chapters/one.typ"
#include "chapters/two.typ"
