#let cv = json(sys.inputs.cv)

#set document(title: cv.name)
#set page("us-letter", margin: 0.5in)
#set text(font: cv.font, lang: cv.lang, size: 10pt)
#set par(leading: 0.62em, spacing: 0.7em)
#set list(indent: 0.85em, body-indent: 0.45em, spacing: 0.5em)
#set heading(outlined: false)

#show heading: set text(size: 11pt, weight: "bold")

#let section(title) = block(above: 1.0em, below: 0.65em, sticky: true, [
  #heading(title)
  #v(0.2em)
  #line(length: 100%, stroke: 0.45pt)
])

#let dated(title, date) = if date != none or title != [] {
  block(above: 0pt, below: 0.58em, sticky: true, title + if date != none { h(1fr) + box(text(date)) })
}

#let entry-row(left, right) = if left != none or right != none {
  block(above: 0pt, below: 0.58em, sticky: true,
    left + if right != none { h(1fr) + box(right) },
  )
}

#let details(parts) = {
  let present = parts.filter(part => part != none)
  if present.len() > 0 { text(present.join(" | ")) }
}

#let linked(label, url) = if url == none { text(label) } else { link(url, text(label)) }
#let bullets(items) = if items.len() > 0 { list(..items.map(item => text(item))) }

#align(center, [
  #block(below: 0.55em, text(size: 18pt, weight: "bold", cv.name))
  #block(below: 0.55em, strong(cv.headline))
  #block(below: 0.35em, (
    (text(cv.location), linked(cv.email, "mailto:" + cv.email), text(cv.phone))
    + cv.links.map(entry => box(linked(entry.label, entry.url)))
  ).join[ | ])
])

#section(cv.headings.summary)
#text(cv.summary)

#if cv.experience.len() > 0 {
  section(cv.headings.experience)
  for entry in cv.experience {
    block(below: 0.85em)[
      #entry-row(if entry.company != none { strong(entry.company) }, details((entry.location, entry.work_mode)))
      #entry-row(if entry.role != none { emph(entry.role) }, if entry.date != none { text(entry.date) })
      #bullets(entry.bullets)
    ]
  }
}

#if cv.skills.len() > 0 {
  section(cv.headings.skills)
  for group in cv.skills {
    block(above: 0pt, below: 0.55em)[
      #if group.items.len() > 0 {
        strong(group.category + ":") + text(" " + group.items.join(", "))
      } else {
        strong(group.category)
      }
    ]
  }
}

#if cv.education.len() > 0 {
  section(cv.headings.education)
  for entry in cv.education {
    block(below: 0.75em)[
      #entry-row(strong(entry.institution), if entry.location != none { text(entry.location) })
      #entry-row(emph(entry.degree), if entry.date != none { text(entry.date) })
      #if entry.description != none { block(above: 0pt, below: 0.55em, text(entry.description)) }
      #bullets(entry.bullets)
    ]
  }
}

#if cv.languages.len() > 0 {
  section(cv.headings.languages)
  text(cv.languages.join(" | "))
}

#if cv.projects.len() > 0 {
  section(cv.headings.projects)
  for entry in cv.projects {
    block(below: 0.85em)[
      #block(above: 0pt, below: 0.58em, sticky: true,
        strong(entry.name) + if entry.url != none {
          set text(size: 0.9em, fill: rgb("#555555"))
          [ · ] + linked(entry.url_label, entry.url)
        },
      )
      #if entry.description != none { block(above: 0pt, below: 0.55em, text(entry.description)) }
      #bullets(entry.bullets)
    ]
  }
}

#if cv.certifications.len() > 0 {
  section(cv.headings.certifications)
  for entry in cv.certifications {
    block(below: 0.75em)[
      #dated(strong(linked(entry.name, entry.url)), entry.date)
      #details((entry.issuer,))
    ]
  }
}
