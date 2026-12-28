// The e-book has no pages, so it does not use the page design of main.typ.
#import "design.typ": lectures

#set document(title: "The Chemical History of a Candle", author: "Michael Faraday")
#set text(lang: "en", region: "GB")

#include "chapters/preface.typ"

#show: lectures
#include "chapters/1-the-flame.typ"
#include "chapters/2-brightness.typ"
#include "chapters/3-water.typ"
#include "chapters/4-hydrogen.typ"
#include "chapters/5-the-air.typ"
#include "chapters/6-carbon.typ"
#set heading(numbering: none)
#include "chapters/platinum.typ"

#bibliography("library.yml", title: "Works")
