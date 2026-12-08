// Minimal single-column resume (in the spirit of "Jake's Resume"),
// rendering data in JSON Resume format: https://jsonresume.org/schema

#let months = ("Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec")

// "2022-12" / "2022-12-01" -> "Dec 2022"; "2016" -> "2016"; missing -> "Present".
#let format-date(date) = {
  if date == none or date == "" { return "Present" }
  let parts = str(date).split("-")
  if parts.len() >= 2 { months.at(int(parts.at(1)) - 1) + " " + parts.at(0) } else { parts.at(0) }
}

#let date-range(item) = {
  let start = item.at("startDate", default: none)
  let end = item.at("endDate", default: none)
  if start == none and end == none { return none }
  if start == none { return format-date(end) }
  format-date(start) + " – " + format-date(end)
}

// "https://www.linkedin.com/in/x/" -> "linkedin.com/in/x"
#let display-url(url) = url.replace(regex("^https?://(www\.)?"), "").trim("/", at: end)

#let section(title, body) = {
  heading(level: 1, title)
  pad(left: 0.15in, body)
}

// Two-line entry: bold title + location, italic subtitle + dates, then bullets.
#let entry(title: none, location: none, subtitle: none, dates: none, highlights: ()) = block(
  above: 0.75em,
  below: 0.75em,
)[
  #grid(
    columns: (1fr, auto),
    align: (left, right),
    row-gutter: 0.55em,
    strong(title), location,
    ..if subtitle != none or dates != none {
      (text(size: 10pt, emph(subtitle)), text(size: 10pt, emph(dates)))
    },
  )
  #if highlights.len() > 0 {
    set text(size: 10pt)
    list(..highlights)
  }
]

#let resume(data, paper: "a4") = {
  let basics = data.at("basics", default: (:))
  let name = basics.at("name", default: "")

  set document(title: name + " – CV", author: name)
  set page(paper: paper, margin: (x: 0.5in, y: 0.45in))
  set text(font: "New Computer Modern", size: 11pt, lang: "en", hyphenate: false)
  set par(justify: false, leading: 0.5em, spacing: 0.65em)
  set list(indent: 0.1in, body-indent: 0.5em, spacing: 0.5em, marker: [$compose$])

  show heading.where(level: 1): it => block(
    width: 100%,
    above: 1.1em,
    below: 0.7em,
    stroke: (bottom: 0.5pt),
    inset: (bottom: 0.25em),
    text(size: 12pt, weight: "regular", smallcaps(it.body)),
  )

  // Header: name and a single contact line.
  {
    set align(center)
    text(size: 24pt, weight: "bold", name)
    v(-0.6em)
    let contacts = ()
    if basics.at("phone", default: none) != none { contacts.push(basics.phone) }
    if basics.at("email", default: none) != none {
      contacts.push(underline(link("mailto:" + basics.email, basics.email)))
    }
    if basics.at("url", default: none) != none {
      contacts.push(underline(link(basics.url, display-url(basics.url))))
    }
    for profile in basics.at("profiles", default: ()) {
      if profile.at("url", default: none) != none {
        contacts.push(underline(link(profile.url, display-url(profile.url))))
      }
    }
    text(size: 10pt, contacts.join[ | ])
  }

  if basics.at("summary", default: none) != none {
    section("About me", basics.summary)
  }

  let skills = data.at("skills", default: ())
  if skills.len() > 0 {
    section("Technical Skills", {
      set par(spacing: 0.8em)
      set text(size: 10pt)
      for skill in skills [
        *#skill.name*: #skill.at("keywords", default: ()).join(", ").

      ]
    })
  }

  let work = data.at("work", default: ())
  if work.len() > 0 {
    section("Experience", for job in work {
      entry(
        title: job.at("name", default: none),
        location: job.at("location", default: none),
        subtitle: job.at("position", default: none),
        dates: date-range(job),
        highlights: job.at("highlights", default: ()),
      )
    })
  }

  let projects = data.at("projects", default: ())
  if projects.len() > 0 {
    section("Projects", for project in projects {
      let keywords = project.at("keywords", default: ())
      entry(
        title: project.at("name", default: none),
        location: if keywords.len() > 0 { text(size: 10pt, keywords.join(", ")) },
        subtitle: project.at("description", default: none),
        dates: date-range(project),
        highlights: project.at("highlights", default: ()),
      )
    })
  }

  let education = data.at("education", default: ())
  if education.len() > 0 {
    section("Education", for school in education {
      let degree = (school.at("studyType", default: none), school.at("area", default: none))
        .filter(x => x != none)
        .join(" in ")
      entry(
        title: school.at("institution", default: none),
        location: school.at("location", default: none),
        subtitle: degree,
        dates: date-range(school),
        highlights: school.at("courses", default: ()),
      )
    })
  }

  let certificates = data.at("certificates", default: ())
  if certificates.len() > 0 {
    section("Certificates", {
      set text(size: 10pt)
      for cert in certificates {
        grid(
          columns: (1fr, auto),
          align: (left, right),
          [*#cert.name*#if cert.at("issuer", default: none) != none [, #cert.issuer]],
          if cert.at("date", default: none) != none { emph(format-date(cert.date)) },
        )
      }
    })
  }

  let languages = data.at("languages", default: ())
  if languages.len() > 0 {
    section("Languages", text(size: 10pt, languages
      .map(l => [*#l.language*#if l.at("fluency", default: none) != none [ (#l.fluency)]])
      .join(", ")))
  }
}
