#import "design.typ": book, lectures, title

#set document(title: "The Chemical History of a Candle", author: "Michael Faraday")
#set page(paper: "uk-book-b", margin: (inside: 19mm, outside: 22mm, top: 24mm, bottom: 27mm))
#set text(font: "Libertinus Serif", size: 11pt, lang: "en", region: "GB")
#set par(justify: true, leading: 0.62em, spacing: 0.62em, first-line-indent: 1.2em)
#show: book

#page(header: none, footer: none, align(center)[
  #v(24mm)
  #text(size: 27pt, par(justify: false, leading: 0.5em, first-line-indent: 0em, title))
  #v(5mm)
  #text(size: 11pt, style: "italic")[A course of lectures delivered before\ a juvenile audience at the Royal Institution]
  #v(9mm)
  #image("figures/fig-03.png", alt: "The flame of a candle", height: 48mm)
  #v(9mm)
  #text(size: 14pt)[Michael Faraday]
  #v(1mm)
  #text(size: 10pt, style: "italic")[Edited by William Crookes]
])
#pagebreak(to: "odd")

#include "chapters/preface.typ"
#pagebreak(to: "odd")
#outline(depth: 1)

#show: lectures
#pagebreak(to: "odd")
#include "chapters/1-the-flame.typ"
#include "chapters/2-brightness.typ"
#include "chapters/3-water.typ"
#include "chapters/4-hydrogen.typ"
#include "chapters/5-the-air.typ"
#include "chapters/6-carbon.typ"
#set heading(numbering: none)
#include "chapters/platinum.typ"

#bibliography("library.yml", title: "Works")
