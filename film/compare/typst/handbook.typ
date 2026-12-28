#let idx(term) = [#metadata(term)<index-entry>]

#let boxed(kind) = (name, body) => figure(
  kind: "theorem", supplement: kind, caption: none, numbering: n => numbering("1.1", counter(heading).get().first(), n),
  block(width: 100%, inset: 8pt, stroke: (left: 2pt + rgb("#335577")), fill: luma(247))[
    #set align(left)
    *#kind #context { numbering("1.1", counter(heading).get().first(), counter(figure.where(kind: "theorem")).get().first()) } (#name).* #emph(body)
  ],
)
#let theorem = boxed("Theorem")
#let lemma = boxed("Lemma")
#let definition = boxed("Definition")
#let proof(body) = [_Proof._ #body #h(1fr) $square$]
#let epigraph(body, who) = align(right, block(width: 60%)[#set text(size: 9pt); #emph(body) \ --- #who])

#let data-table(path) = {
  let rows = csv(path)
  show table.cell.where(y: 0): strong
  set text(size: 8pt)
  table(columns: (auto, auto, auto, auto, 1fr), stroke: none, align: (left, right, right, center, left),
    fill: (_, y) => if y > 0 and calc.odd(y) { luma(242) },
    table.hline(), table.header(..rows.first()), table.hline(stroke: 0.5pt), ..rows.slice(1).flatten(), table.hline())
}

#let plot(waves, damp, seed) = box(width: 9cm, height: 4cm, stroke: 0.5pt + luma(150), {
  for k in range(3) {
    let points = range(0, 61).map(i => {
      let x = i / 60
      (x * 100%, 50% - 45% * calc.sin(x * waves * 6.28 + k + seed) * calc.exp(-x * damp))
    })
    place(curve(stroke: (blue, red, green).at(k) + 0.8pt, curve.move(points.first()), ..points.slice(1).map(p => curve.line(p))))
  }
})

#let running-head() = context {
  let page = here().page()
  if query(heading.where(level: 1)).any(it => it.location().page() == page) { return }
  let chapter = query(selector(heading.where(level: 1)).before(here()))
  let section = query(selector(heading.where(level: 2)).before(here()))
  set text(size: 8pt)
  if calc.even(page) { counter(std.page).display(); h(1fr); if chapter.len() > 0 { smallcaps(chapter.last().body) } } else {
    if section.len() > 0 { emph(section.last().body) }
    h(1fr)
    counter(std.page).display()
  }
}

#let book(title: "", author: "", body) = {
  set document(title: title, author: author)
  set page(width: 6in, height: 9in, margin: (inside: 0.8in, outside: 0.6in, y: 0.75in), numbering: "i", header: running-head(), footer: none)
  set text(font: "Libertinus Serif", size: 10pt, lang: "en")
  set par(justify: true, first-line-indent: 1.2em, spacing: 0.65em)
  set heading(numbering: "1.1.1")
  show heading.where(level: 1): it => {
    pagebreak(weak: true, to: "odd")
    counter(figure.where(kind: image)).update(0)
    counter(figure.where(kind: table)).update(0)
    counter(figure.where(kind: "theorem")).update(0)
    counter(math.equation).update(0)
    v(3cm)
    text(size: 22pt, it)
    v(1cm)
  }
  let by-chapter(n) = numbering("1.1", counter(heading).get().first(), n)
  set math.equation(numbering: n => "(" + by-chapter(n) + ")")
  set figure(numbering: by-chapter)
  show figure.where(kind: table): set block(breakable: true)
  show figure.where(kind: "theorem"): set block(breakable: true)
  show raw.where(block: true): it => block(fill: luma(245), inset: 8pt, radius: 3pt, width: 100%, text(size: 7.5pt, it))
  align(center + horizon)[#text(size: 28pt, title) \ #v(1cm) #author]
  pagebreak()
  outline(depth: 2)
  outline(title: "Figures", target: figure.where(kind: image))
  outline(title: "Tables", target: figure.where(kind: table))
  pagebreak(to: "odd")
  set page(numbering: "1")
  counter(page).update(1)
  body
}
#let back-matter() = pagebreak(weak: true)
#let make-index() = {
  heading(numbering: none)[Index]
  set par(first-line-indent: 0pt, justify: false)
  set text(size: 8pt)
  columns(2, context {
    let found = (:)
    for entry in query(<index-entry>) {
      let pages = found.at(entry.value, default: ())
      let number = counter(page).at(entry.location()).first()
      if number not in pages { pages.push(number) }
      found.insert(entry.value, pages)
    }
    for term in found.keys().sorted() [#term, #found.at(term).map(str).join(", ") \ ]
  })
}
