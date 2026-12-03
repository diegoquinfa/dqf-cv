#let letter = json(sys.inputs.letter)

#set document(title: letter.subject, author: letter.name)
#set page("us-letter", margin: (x: 0.85in, y: 0.75in))
#set text(font: "Liberation Serif", lang: letter.lang, size: 11pt, hyphenate: false, ligatures: false)
#set par(leading: 0.65em)

#let contact(content) = block(above: 0pt, below: 0.32em, content)
#let part(content) = block(above: 0pt, below: 0.95em, content)

#block(below: 1.25em)[
  #block(above: 0pt, below: 0.45em, sticky: true, text(size: 17pt, weight: "bold", letter.name))
  #if letter.location != none { contact(text(letter.location)) }
  #if letter.email != none { contact(link("mailto:" + letter.email, text(letter.email))) }
  #if letter.phone != none { contact(text(letter.phone)) }
  #for entry in letter.links { contact(link(entry.url, text(entry.label))) }
]

#if letter.date != none { part(text(letter.date)) }
#if letter.recipient != none {
  part(letter.recipient.map(line => text(line)).join(linebreak()))
}
#part(strong(letter.subject))
#part(text(letter.salutation))
#for paragraph in letter.paragraphs { part(text(paragraph)) }
#block(above: 0pt, breakable: false)[
  #part(text(letter.closing))
  #text(letter.name)
]
