// The book index. Presswork made this file, and you can change it.
//
// #index("paper")                 adds this page to the term "paper".
// #index("paper", "grain")        adds this page to "grain" below "paper".
// #index("stock", see: "paper")   sends the reader from "stock" to "paper".
// #print-index()                  shows the index.

#let _columns = columns

#let index(..terms, see: none) = {
  let terms = terms.pos()
  assert(
    terms.len() > 0 and terms.all(term => type(term) == str and term.trim() != ""),
    message: "index() needs one or more terms in quotation marks",
  )
  [#metadata((terms: terms, see: see))<index-entry>]
}

#let _page-number(place) = {
  let pattern = place.page-numbering()
  if type(pattern) == str {
    numbering(pattern, ..counter(page).at(place)).trim(regex("[^\p{L}\p{N}]+"))
  } else if pattern == none {
    str(place.page())
  } else {
    str(counter(page).at(place).first())
  }
}

#let _add(tree, terms, place, see) = {
  let name = terms.first()
  let entry = tree.at(name, default: (places: (), see: (), entries: (:)))
  if terms.len() > 1 {
    entry.entries = _add(entry.entries, terms.slice(1), place, see)
  } else if see != none {
    if see not in entry.see {
      entry.see.push(see)
    }
  } else if entry.places.all(known => known.page() != place.page()) {
    entry.places.push(place)
  }
  tree.insert(name, entry)
  tree
}

#let _pages(places) = {
  let runs = ()
  for place in places {
    if runs.len() > 0 and runs.last().last().page() + 1 == place.page() {
      runs.last().push(place)
    } else {
      runs.push((place,))
    }
  }
  let number(place) = link(place, _page-number(place))
  runs
    .map(run => if run.len() > 2 {
      (number(run.first()) + [–] + number(run.last()),)
    } else {
      run.map(number)
    })
    .flatten()
}

#let _entries(tree, depth) = {
  let letter = none
  for name in tree.keys().sorted(key: lower) {
    let entry = tree.at(name)
    let first = lower(name.clusters().first())
    if depth == 0 and letter != none and letter != first {
      v(1.2em, weak: true)
    }
    letter = first
    let details = _pages(entry.places)
    if entry.see.len() > 0 {
      details.push([_see_ #entry.see.join([; ])])
    }
    block(above: 0.55em, below: 0.55em, inset: (left: depth * 1em), par(
      justify: false,
      hanging-indent: 1em,
      first-line-indent: 0pt,
      (name, ..details).join([, ]),
    ))
    _entries(entry.entries, depth + 1)
  }
}

#let print-index(title: [Index], columns: 2) = {
  if title != none {
    heading(numbering: none, title)
  }
  context {
    let tree = (:)
    for mark in query(<index-entry>) {
      tree = _add(tree, mark.value.terms, mark.location(), mark.value.see)
    }
    _columns(columns, _entries(tree, 0))
  }
}
