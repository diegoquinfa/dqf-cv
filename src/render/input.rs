use serde_json::{Value, json};

use crate::domain::{
    CoverLetter, CvDocument, Date, DateRange, DomainError, Font, Language, LocalizedText, Section,
};

pub(super) fn localize<'a>(doc: &'a CvDocument, language: Language) -> Result<Value, DomainError> {
    let text = |value: &'a LocalizedText| value.resolve(language);
    let optional = |value: Option<&'a LocalizedText>| value.map(text);
    let bullets = |values: &'a [LocalizedText]| values.iter().map(text).collect::<Vec<_>>();

    let experience = collect(&doc.experience, |entry| {
        Ok(json!({
            "company": optional(entry.company.as_ref()),
            "role": optional(entry.role.as_ref()),
            "location": optional(entry.location.as_ref()),
            "work_mode": optional(entry.work_mode.as_ref()),
            "date": format_dates(entry.start, entry.end, language)?,
            "bullets": bullets(&entry.bullets),
        }))
    })?;
    let education = collect(&doc.education, |entry| {
        Ok(json!({
            "degree": text(&entry.degree),
            "institution": text(&entry.institution),
            "location": optional(entry.location.as_ref()),
            "date": format_dates(entry.start, entry.end, language)?,
            "description": optional(entry.description.as_ref()),
            "bullets": bullets(&entry.bullets),
        }))
    })?;
    let certifications = collect(&doc.certifications, |entry| {
        Ok(json!({
            "name": text(&entry.name),
            "issuer": optional(entry.issuer.as_ref()),
            "date": entry.date.map(|date| date.format(language)).transpose()?,
            "url": entry.url,
        }))
    })?;

    Ok(json!({
        "font": match doc.settings.font {
            Font::Serif => "Liberation Serif",
            Font::Sans => "Liberation Sans",
        },
        "lang": match language {
            Language::En => "en",
            Language::Es => "es",
        },
        "headings": {
            "summary": Section::Summary.heading(language),
            "experience": Section::Experience.heading(language),
            "skills": Section::Skills.heading(language),
            "education": Section::Education.heading(language),
            "languages": Section::Languages.heading(language),
            "projects": Section::Projects.heading(language),
            "certifications": Section::Certifications.heading(language),
        },
        "name": text(&doc.name),
        "headline": text(&doc.headline),
        "location": text(&doc.location),
        "email": doc.email,
        "phone": doc.phone,
        "links": doc.links.iter().map(|link| json!({
            "label": text(&link.label),
            "url": link.url,
        })).collect::<Vec<_>>(),
        "summary": text(&doc.summary),
        "experience": experience,
        "skills": doc.skills.iter().map(|group| json!({
            "category": text(&group.category),
            "items": bullets(&group.items),
        })).collect::<Vec<_>>(),
        "education": education,
        "languages": doc.languages.iter().map(|entry|
            format!("{}: {}", text(&entry.name), text(&entry.level))
        ).collect::<Vec<_>>(),
        "projects": doc.projects.iter().map(|entry| json!({
            "name": text(&entry.name),
            "description": optional(entry.description.as_ref()),
            "url": entry.url,
            "bullets": bullets(&entry.bullets),
        })).collect::<Vec<_>>(),
        "certifications": certifications,
    }))
}

pub(super) fn localize_letter<'a>(doc: &'a CoverLetter, language: Language) -> Value {
    let text = |value: &'a LocalizedText| value.resolve(language);
    let optional = |value: Option<&'a LocalizedText>| value.map(text);

    json!({
        "lang": match language {
            Language::En => "en",
            Language::Es => "es",
        },
        "name": text(&doc.name),
        "location": optional(doc.location.as_ref()),
        "email": doc.email,
        "phone": doc.phone,
        "links": doc.links.iter().map(|link| json!({
            "label": text(&link.label),
            "url": link.url,
        })).collect::<Vec<_>>(),
        "date": optional(doc.date.as_ref()),
        "recipient": optional(doc.recipient.as_ref()).map(|text| text.lines().collect::<Vec<_>>()),
        "subject": text(&doc.subject),
        "salutation": text(&doc.salutation),
        "paragraphs": doc.paragraphs.iter().map(text).collect::<Vec<_>>(),
        "closing": text(&doc.closing),
    })
}

fn collect<'a, T, U>(
    entries: &'a [T],
    project: impl FnMut(&'a T) -> Result<U, DomainError>,
) -> Result<Vec<U>, DomainError> {
    entries.iter().map(project).collect()
}

fn format_dates(
    start: Option<Date>,
    end: Option<Date>,
    language: Language,
) -> Result<Option<String>, DomainError> {
    match start {
        Some(start) => DateRange { start, end }.format(language).map(Some),
        None => end.map(|date| date.format(language)).transpose(),
    }
}
