
// Complex figures, drawn in Typst
#let hues = (rgb("#2f5d8a"), rgb("#b5472f"), rgb("#3f7f4f"), rgb("#8a6a1f"), rgb("#6b4a8a"))
#let axes(seed, waves: 2, xname: "x", yname: "y") = layout(size => {
  let (w, h) = (size.width, 3.1cm)
  let (l, b) = (18pt, 14pt)
  let (pw, ph) = (w - l - 4pt, h - b - 4pt)
  box(width: w, height: h, {
    for i in range(0, 6) {
      let y = 4pt + ph * i / 5
      place(line(start: (l, y), end: (l + pw, y), stroke: 0.3pt + luma(210)))
      place(dx: 0pt, dy: y - 3pt, box(width: l - 3pt, align(right, text(size: 5pt, str(5 - i)))))
      let x = l + pw * i / 5
      place(line(start: (x, 4pt), end: (x, 4pt + ph), stroke: 0.3pt + luma(210)))
      place(dx: x - 4pt, dy: 6pt + ph, text(size: 5pt, str(i * 20)))
    }
    for k in range(4) {
      let points = range(0, 101).map(i => {
        let t = i / 100
        (l + pw * t, 4pt + ph * (0.5 - 0.42 * calc.sin(t * waves * 6.28 + k * 0.9 + seed) * calc.exp(-t * (0.3 + k * 0.4))))
      })
      place(curve(stroke: hues.at(k) + 0.6pt, curve.move(points.first()), ..points.slice(1).map(p => curve.line(p))))
      place(dx: l + 4pt + k * 22pt, dy: 5pt, box(fill: white, inset: 1pt, text(size: 5pt, fill: hues.at(k), "s" + str(k + 1))))
    }
    place(rect(width: 0pt, height: 0pt))
    place(dx: l, dy: 4pt, rect(width: pw, height: ph, stroke: 0.5pt))
    place(dx: l + pw / 2, dy: h - 7pt, text(size: 5.5pt, emph(xname)))
  })
})
#let panels(seed, names) = grid(columns: (1fr, 1fr), gutter: 8pt, ..names.enumerate().map(((i, name)) => stack(spacing: 4pt,
  axes(seed + i, waves: 1 + calc.rem(seed + i, 4), xname: name), text(size: 7pt)[(#numbering("a", i + 1)) #name])))
#let network(n, seed, names) = context {
  let (w, h) = (11cm, 6.5cm)
  let at = i => {
    let a = i / n * 6.283
    let d = 0.55 + 0.4 * calc.abs(calc.sin(i * 2.4 + seed))
    (w / 2 + calc.cos(a) * d * w * 0.44, h / 2 + calc.sin(a) * d * h * 0.44)
  }
  box(width: w, height: h, {
    for i in range(n) { for j in (1, 3, 7) {
      let (p, q) = (at(i), at(calc.rem(i * j + seed + j, n)))
      place(curve(stroke: 0.4pt + hues.at(calc.rem(i + j, 5)).lighten(30%), curve.move(p), curve.quad((w / 2, h / 2), q)))
    } }
    for i in range(n) {
      let (x, y) = at(i)
      let label = text(size: 5.5pt, names.at(calc.rem(i, names.len())))
      let s = measure(label)
      place(dx: x - s.width / 2 - 3pt, dy: y - s.height / 2 - 2pt, rect(fill: hues.at(calc.rem(i, 5)).lighten(80%), stroke: 0.4pt + hues.at(calc.rem(i, 5)), radius: 2pt, inset: (x: 3pt, y: 2pt), label))
    }
  })
}
#let heatmap(rows, cols, seed) = {
  set text(size: 5pt)
  let scale = gradient.linear(rgb("#f4f1e8"), rgb("#2f5d8a"))
  grid(columns: (auto,) + (1fr,) * cols, inset: 2.2pt, align: center + horizon,
    [], ..range(cols).map(c => strong(str(c + 1))),
    ..range(rows).map(r => (strong(numbering("A", r + 1)), ..range(cols).map(c => {
      let v = 0.5 + 0.5 * calc.sin(r * 0.7 + seed) * calc.cos(c * 0.5 + seed)
      grid.cell(fill: scale.sample(v * 100%), text(fill: if v > 0.6 { white } else { black }, str(calc.round(v, digits: 2))))
    }))).flatten())
}
#let flow(seed, names) = layout(size => {
  let cols = 3
  let (cw, ch) = (size.width / cols, 1.5cm)
  let rows = calc.ceil(names.len() / cols)
  box(width: size.width, height: ch * rows, {
    for (i, name) in names.enumerate() {
      let (c, r) = (calc.rem(i, cols), calc.quo(i, cols))
      let label = block(width: cw - 26pt, align(center, text(size: 6.5pt, name)))
      let s = measure(label)
      let (x, y) = (c * cw + 8pt, r * ch + (ch - s.height - 10pt) / 2)
      place(dx: x, dy: y, rect(width: cw - 16pt, height: s.height + 10pt, radius: if calc.odd(i + seed) { 6pt } else { 0pt }, stroke: 0.6pt + hues.at(calc.rem(i, 5)), fill: hues.at(calc.rem(i, 5)).lighten(88%), align(center + horizon, label)))
      if c < cols - 1 and i + 1 < names.len() {
        let (a, m) = (x + cw - 16pt, r * ch + ch / 2)
        place(line(start: (a, m), end: (a + 13pt, m), stroke: 0.6pt))
        place(polygon(fill: black, (a + 16pt, m), (a + 12pt, m - 2pt), (a + 12pt, m + 2pt)))
      } else if i + 1 < names.len() {
        let m = r * ch + ch - 2pt
        place(curve(stroke: 0.6pt, curve.move((x + cw / 2, y + s.height + 10pt)), curve.line((x + cw / 2, m)), curve.line((cw / 2, m)), curve.line((cw / 2, m + 6pt))))
      }
    }
  })
})
#let grouped-table(seed, names) = {
  set text(size: 7.5pt)
  table(columns: (auto, auto) + (1fr,) * 6, stroke: 0.3pt + luma(160), align: (left, left) + (right,) * 6,
    table.header(table.cell(rowspan: 2)[*Group*], table.cell(rowspan: 2)[*Item*], table.cell(colspan: 3, align: center)[*First series*], table.cell(colspan: 3, align: center)[*Second series*],
      ..([_n_], [_mean_], [_sd_]) * 2),
    ..range(calc.quo(names.len(), 3)).map(g => (table.cell(rowspan: 3, align: horizon, rotate(-90deg, reflow: true, text(size: 6pt, "Group " + str(g + 1)))),
      ..range(3).map(i => (names.at(g * 3 + i), ..range(6).map(c => str(calc.round(calc.abs(calc.sin(seed + g * 5 + i * 3 + c)) * 100, digits: 1))))))).flatten())
}
#let part(title) = {
  pagebreak(weak: true, to: "odd")
  counter("part").step()
  [#metadata(title)<part-entry>]
  align(center + horizon)[#text(size: 14pt)[Part #context counter("part").display("I")] \ #v(6mm) #text(size: 26pt, title)]
}
