
#let sheets = calc.ceil(pages / 2)
#let spine = sheets * sheet + extra

#let _odd = (
  "0001101", "0011001", "0010011", "0111101", "0100011",
  "0110001", "0101111", "0111011", "0110111", "0001011",
)
#let _right(digit) = _odd.at(digit).clusters().map(bit => if bit == "1" { "0" } else { "1" }).join()
#let _even(digit) = _right(digit).rev()
#let _signs = (
  "OOOOOO", "OOEOEE", "OOEEOE", "OOEEEO", "OEOOEE",
  "OEEOOE", "OEEEOO", "OEOEOE", "OEOEEO", "OEEOEO",
)
#let _price-signs = (
  "EEOOO", "EOEOO", "EOOEO", "EOOOE", "OEEOO",
  "OOEEO", "OOOEE", "OEOEO", "OEOOE", "OOEOE",
)
#let _digits(code) = code.replace(regex("[^0-9]"), "").clusters().map(int)
#let _signed(digits, signs) = digits.zip(signs.clusters()).map(((digit, sign)) => {
  if sign == "O" { _odd.at(digit) } else { _even(digit) }
})

#let _isbn-bars(code) = {
  let digits = _digits(code)
  assert(digits.len() == 13, message: "an ISBN for a barcode has 13 digits")
  let left = _signed(digits.slice(1, 7), _signs.at(digits.first())).join()
  "101" + left + "01010" + digits.slice(7).map(_right).join() + "101"
}

#let _price-bars(code) = {
  let digits = _digits(code)
  assert(digits.len() == 5, message: "a price code has 5 digits")
  let (a, b, c, d, e) = digits
  let sign = calc.rem(3 * (a + c + e) + 9 * (b + d), 10)
  "01011" + _signed(digits, _price-signs.at(sign)).join("01")
}

#let _bars(bits, x, y, module, height) = {
  for run in bits.matches(regex("1+")) {
    place(
      top + left,
      dx: x + run.start * module,
      dy: y,
      rect(width: (run.end - run.start) * module, height: height, fill: black, stroke: none),
    )
  }
}

// The barcode of the ISBN, with the price code if there is one.
// At 100% a bar has a width of 0.33mm. A scanner reads 80% to 200%.
#let barcode(isbn, price: "", module: 0.33mm) = {
  let black = cmyk(0%, 0%, 0%, 100%)
  let height = 69.24 * module
  let top-space = 12 * module
  let digits = _digits(isbn).map(str)
  let has-price = price.trim() != ""
  let width = if has-price { 168 * module } else { 113 * module }
  let number(body) = text(font: "DejaVu Sans Mono", size: 9.5 * module, fill: black, body)
  let label(x, w, y, parts) = place(top + left, dx: x, dy: y, box(width: w, {
    set align(center)
    number(parts.join(h(1fr)))
  }))
  block(width: width, height: top-space + height + 9 * module, fill: white, breakable: false, {
    set par(leading: 0pt, spacing: 0pt, justify: false)
    place(top + center, dy: 2 * module, text(
      font: "Libertinus Serif",
      size: 9.6 * module,
      fill: black,
      "ISBN " + isbn,
    ))
    let bits = _isbn-bars(isbn)
    let y = top-space
    _bars(bits, 11 * module, y, module, height)
    for (start, end) in ((0, 3), (45, 50), (92, 95)) {
      _bars(bits.slice(start, end), (11 + start) * module, y, module, height + 5 * module)
    }
    let below = y + height + 1 * module
    place(top + left, dx: 2 * module, dy: below, number(digits.first()))
    label(15 * module, 40 * module, below, digits.slice(1, 7))
    label(62 * module, 40 * module, below, digits.slice(7))
    if has-price {
      let x = 115 * module
      _bars(_price-bars(price), x, y + 9 * module, module, height - 4 * module)
      label(x + 2 * module, 43 * module, y, _digits(price).map(str))
    }
  })
}

// Presswork gives this input to make the cover image of an e-book.
#let _only-front = sys.inputs.at("part", default: "") == "front"

// Typst 0.15 has a bleed for pages. In older versions, the page contains it.
#let _has-bleed = sys.version >= version(0, 15, 0)
#let _edge = if _has-bleed { 0pt } else { bleed }

#set document(title: title, author: author)
#set page(
  width: if _only-front { trim.width } else { 2 * trim.width + spine + 2 * _edge },
  height: if _only-front { trim.height } else { trim.height + 2 * _edge },
  margin: 0pt,
  fill: background,
  ..if _has-bleed and not _only-front { (bleed: bleed) } else { (:) },
)
#set text(font: font, fill: ink, size: 10.5pt)
#set par(justify: false)

#let back = {
  block(width: 100%, blurb)
  if isbn != "" {
    place(bottom + right, barcode(isbn, price: price))
  }
}

#let front = {
  v(18%)
  block(below: 16pt, text(size: 32pt, weight: "bold", hyphenate: false, title))
  if subtitle != "" {
    block(text(size: 15pt, style: "italic", subtitle))
  }
  place(bottom + left, text(size: 15pt, author))
}

#let _panel(x, y, width, body) = place(
  top + left,
  dx: x,
  dy: y,
  block(width: width, height: trim.height, inset: 15mm, body),
)

// Printers do not permit a text on a thin spine.
#let spine-text = if spine >= 6mm {
  let size = calc.min(12pt, spine * 0.5)
  place(
    top + left,
    dx: _edge + trim.width,
    dy: _edge,
    box(width: spine, height: trim.height, align(center + horizon, rotate(90deg, reflow: true, {
      box(width: trim.height - 30mm, text(size: size, {
        strong(title)
        h(1fr)
        author
      }))
    }))),
  )
}

#if _only-front {
  _panel(0pt, 0pt, trim.width, front)
} else {
  _panel(_edge, _edge, trim.width, back)
  spine-text
  _panel(_edge + trim.width + spine, _edge, trim.width, front)
}

// This input shows the folds in the preview of Presswork.
#if sys.inputs.at("guides", default: "") == "yes" {
  let guide = (paint: ink, thickness: 0.5pt, dash: "dashed")
  for x in (_edge + trim.width, _edge + trim.width + spine) {
    place(top + left, dx: x, line(length: 100%, angle: 90deg, stroke: guide))
  }
}
