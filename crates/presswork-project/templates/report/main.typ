#set document(title: [PROJECT TITLE])
#set page(paper: "a4", margin: 2.5cm, numbering: "1")
#set text(font: "Libertinus Serif", size: 11pt, lang: "en")
#set par(justify: true)
#show heading: set par(justify: false)
#set heading(numbering: "1.1")

#page(numbering: none)[
  #set par(justify: false)
  #v(6cm)
  #text(size: 28pt, weight: "bold")[PROJECT TITLE]

  Your name
]

#outline(title: [Contents])
#pagebreak()

= Summary

Write the result of the report here, in one or two paragraphs.

= Results

@values shows the values.

#figure(
  table(
    columns: 2,
    table.header([*Item*], [*Value*]),
    [The first item], [1],
    [The second item], [2],
  ),
  caption: [Write what the table shows.],
) <values>

= Next steps
