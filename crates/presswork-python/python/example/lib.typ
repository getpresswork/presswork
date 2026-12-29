#let accent = rgb("#0000ff")
#let sheet(page-width: 100mm, body) = { set page(width: page-width); body }
#let letter-head(name, first-line: "Dear") = {
  let start = if type(first-line) == str { first-line } else { first-line + 1 }
  [#start #name]
}
