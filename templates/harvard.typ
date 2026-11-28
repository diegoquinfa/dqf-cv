#let cv = json(sys.inputs.cv)

#set document(title: cv.name)
#set page("us-letter", margin: 0.5in)
#set text(font: cv.font, lang: cv.lang, size: 10pt)
#set par(leading: 0.4em, spacing: 0.5em)
#set list(indent: 0.85em, body-indent: 0.45em, spacing: 0.25em)
#set heading(outlined: false)

#show heading: set text(size: 11pt, weight: "bold")

#let section(title) = block(above: 0.85em, below: 0.45em, sticky: true, [
  #heading(title)
  #v(0.12em)
  #line(length: 100%, stroke: 0.45pt)
])

#let dated(title, date) = if date != none or title != [] {
  block(sticky: true, title + if date != none { h(1fr) + box(text(date)) })
}

#let details(parts) = {
  let present = parts.filter(part => part != none)
  if present.len() > 0 { text(present.join(" | ")) }
}

#let linked(label, url) = if url == none { text(label) } else { link(url, text(label)) }
#let bullets(items) = if items.len() > 0 { list(..items.map(item => text(item))) }

#align(center, [
  #text(size: 19pt, weight: "bold", cv.name) \
  #strong(cv.headline) \
  #(
    (text(cv.location), linked(cv.email, "mailto:" + cv.email), text(cv.phone))
    + cv.links.map(entry => linked(entry.label, entry.url))
  ).join[ | ]
])

#section(cv.headings.summary)
#text(cv.summary)

#if cv.experience.len() > 0 {
  section(cv.headings.experience)
  for entry in cv.experience {
    block(below: 0.5em)[
      #dated(if entry.title != "" { strong(entry.title) } else { [] }, entry.date)
      #details((entry.location, entry.work_mode))
      #bullets(entry.bullets)
    ]
  }
}

#if cv.skills.len() > 0 {
  section(cv.headings.skills)
  for group in cv.skills {
    block(below: 0.2em)[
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
    block(below: 0.45em)[
      #dated(strong(entry.degree) + text(" — " + entry.institution), entry.date)
      #details((entry.location,))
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
    block(below: 0.45em)[
      #block(sticky: true, strong(linked(entry.name, entry.url)))
      #if entry.description != none { text(entry.description) }
      #bullets(entry.bullets)
    ]
  }
}

#if cv.certifications.len() > 0 {
  section(cv.headings.certifications)
  for entry in cv.certifications {
    block(below: 0.45em)[
      #dated(strong(linked(entry.name, entry.url)), entry.date)
      #details((entry.issuer,))
    ]
  }
}
