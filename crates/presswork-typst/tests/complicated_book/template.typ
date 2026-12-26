#let entry(term) = [#metadata(term)<entry>]

#let by-chapter(number) = numbering("1.1", counter(heading).get().first(), number)

#let theorem(name, body) = figure(
  kind: "theorem",
  supplement: [Theorem],
  block(width: 100%, inset: 8pt, stroke: (left: 2pt), fill: luma(247), align(left)[
    *Theorem #context by-chapter(counter(figure.where(kind: "theorem")).get().first()) (#name).*
    #emph(body)
  ]),
)

#let results(path) = {
  let rows = csv(path)
  set text(size: 8pt)
  table(
    columns: (auto, auto, auto, 1fr),
    stroke: none,
    fill: (_, y) => if calc.odd(y) { luma(242) },
    table.header(..rows.first().map(strong)),
    table.hline(),
    ..rows.slice(1).flatten(),
  )
}

#let plot(waves, seed) = box(width: 9cm, height: 4cm, stroke: 0.5pt, {
  for line in range(3) {
    let points = range(61).map(step => {
      let x = step / 60
      (x * 100%, 50% - 45% * calc.sin(x * waves * 6.28 + line + seed) * calc.exp(-x))
    })
    let lines = points.slice(1).map(point => curve.line(point))
    place(curve(stroke: (blue, red, green).at(line), curve.move(points.first()), ..lines))
  }
})

#let running-head = context {
  let page = here().page()
  let chapters = query(heading.where(level: 1))
  if chapters.any(it => it.location().page() == page) { return }
  let level = if calc.even(page) { 1 } else { 2 }
  let above = query(selector(heading.where(level: level)).before(here()))
  if above.len() > 0 { emph(above.last().body) }
  h(1fr)
  counter(std.page).display()
}

#let index() = context {
  let found = (:)
  for entry in query(<entry>) {
    let pages = found.at(entry.value, default: ())
    let number = counter(page).at(entry.location()).first()
    if number not in pages { pages.push(number) }
    found.insert(entry.value, pages)
  }
  columns(2, for term in found.keys().sorted() [
    #term, #found.at(term).map(str).join(", ") \
  ])
}

#let book(body) = {
  set page(width: 6in, height: 9in, margin: 0.7in, numbering: "i", header: running-head, footer: none)
  set text(size: 10pt, lang: "en")
  set par(justify: true, first-line-indent: 1.2em, spacing: 0.65em)
  set heading(numbering: "1.1.1")
  set math.equation(numbering: number => "(" + by-chapter(number) + ")")
  set figure(numbering: by-chapter)
  show heading.where(level: 1): it => {
    pagebreak(weak: true, to: "odd")
    for kind in (image, table, "theorem") { counter(figure.where(kind: kind)).update(0) }
    counter(math.equation).update(0)
    v(3cm)
    it
    v(1cm)
  }
  show figure: set block(breakable: true)
  outline(depth: 2)
  outline(title: [Figures], target: figure.where(kind: image))
  outline(title: [Tables], target: figure.where(kind: table))
  pagebreak(to: "odd")
  set page(numbering: "1")
  counter(page).update(1)
  body
}
