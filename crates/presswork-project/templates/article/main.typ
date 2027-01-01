#set document(title: [PROJECT TITLE])
#set page(paper: "a4", margin: 2.5cm, numbering: "1")
#set text(font: "Libertinus Serif", size: 11pt, lang: "en")
#set par(justify: true)
#show heading: set par(justify: false)
#set heading(numbering: "1.1")

#align(center)[
  #set par(justify: false)
  #text(size: 18pt, weight: "bold")[PROJECT TITLE]

  Your name
]

#pad(x: 1.5cm, y: 0.5cm)[
  *Abstract.* Write what the article shows and why it is important.
]

= Introduction

Write the text here. Cite a work with its key from `works.bib`, for example @moxon1683.

= Method

= Results

= Discussion

#bibliography("works.bib")
