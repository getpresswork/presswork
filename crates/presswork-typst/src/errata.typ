
#set document(title: title + ": " + book)
#set page(width: size.at(0), height: size.at(1), margin: (x: 12%, y: 10%))
#set text(size: 9.5pt, lang: language)
#set par(leading: 0.55em)

#align(center)[
  #block(below: 0.9em, text(size: 15pt, title))
  #emph(book)
]
#v(1.2em)

#let shown = range(3).filter(at => at == 2 or rows.any(row => row.at(at) != ""))
#table(
  columns: shown.map(at => if at == 0 { auto } else { 1fr }),
  stroke: none,
  inset: (x: 0pt, y: 0.45em),
  column-gutter: 1.2em,
  table.hline(stroke: 0.5pt),
  table.header(..shown.map(at => emph(columns.at(at)))),
  table.hline(stroke: 0.5pt),
  ..rows.map(row => shown.map(at => [#row.at(at)])).flatten(),
  table.hline(stroke: 0.5pt),
)
