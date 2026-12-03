//! In-memory checks of PDF text, reading order, and clickable links.

use std::collections::HashSet;
use std::path::Path;

use lopdf::{Document, ObjectId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::{CoverLetter, CvDocument, Language, Section};

/// A PDF could not be loaded for auditing. ATS findings are returned in [`AtsReport`].
#[derive(Clone, Debug, Deserialize, Error, Eq, JsonSchema, PartialEq, Serialize)]
pub enum AtsError {
    #[error("could not read the PDF file: {0}")]
    ReadPdf(String),
    #[error("could not parse the PDF: {0}")]
    InvalidPdf(String),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
pub enum AtsIssueSeverity {
    Error,
    Warning,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
pub struct AtsIssue {
    pub code: String,
    pub severity: AtsIssueSeverity,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
pub struct AtsReport {
    /// True when the audit produced no errors. Warnings do not fail an audit.
    pub passed: bool,
    pub page_count: usize,
    pub max_pages: u32,
    /// Unicode scalar values in `extracted_text`, including whitespace.
    pub character_count: usize,
    pub extracted_text: String,
    pub links: Vec<String>,
    pub issues: Vec<AtsIssue>,
}

impl AtsReport {
    fn issue(&mut self, code: &str, severity: AtsIssueSeverity, message: impl Into<String>) {
        self.passed &= severity != AtsIssueSeverity::Error;
        self.issues.push(AtsIssue {
            code: code.to_owned(),
            severity,
            message: message.into(),
        });
    }

    fn error(&mut self, code: &str, message: impl Into<String>) {
        self.issue(code, AtsIssueSeverity::Error, message);
    }
}

/// Audit a PDF's bytes, checking the supplied headings in order and contact values in its text.
/// Pass empty slices for checks that need no expectations. Whitespace is normalized when matching.
pub fn audit_pdf_bytes(
    bytes: &[u8],
    max_pages: u32,
    expected_headings: &[&str],
    expected_contact: &[&str],
) -> Result<AtsReport, AtsError> {
    let mut report = inspect_pdf(bytes, max_pages)?;
    check_headings(&mut report, expected_headings);
    check_contact(
        &mut report,
        expected_contact
            .iter()
            .enumerate()
            .map(|(index, value)| (format!("field #{}", index + 1), *value)),
    );
    Ok(report)
}

/// Read and audit an existing PDF without assuming a source CV, language, or template.
pub fn audit_pdf_file(path: impl AsRef<Path>, max_pages: u32) -> Result<AtsReport, AtsError> {
    let bytes = std::fs::read(path).map_err(|error| AtsError::ReadPdf(error.to_string()))?;
    audit_pdf_bytes(&bytes, max_pages, &[], &[])
}

/// Audit a Harvard PDF against the source CV's page limit, populated sections and contact details.
pub fn audit_rendered_cv(
    bytes: &[u8],
    doc: &CvDocument,
    language: Language,
) -> Result<AtsReport, AtsError> {
    let expected_headings: Vec<_> = [
        (Section::Summary, true),
        (Section::Experience, !doc.experience.is_empty()),
        (Section::Skills, !doc.skills.is_empty()),
        (Section::Education, !doc.education.is_empty()),
        (Section::Languages, !doc.languages.is_empty()),
        (Section::Projects, !doc.projects.is_empty()),
        (Section::Certifications, !doc.certifications.is_empty()),
    ]
    .into_iter()
    .filter(|(_, populated)| *populated)
    .map(|(section, _)| section.heading(language))
    .collect();

    let mut report = inspect_pdf(bytes, doc.settings.max_pages)?;
    check_headings(&mut report, &expected_headings);
    check_contact(
        &mut report,
        [
            ("name", doc.name.resolve(language)),
            ("email", doc.email.as_str()),
            ("phone", doc.phone.as_str()),
        ],
    );

    let mailto = format!("mailto:{}", doc.email);
    let expected_links = std::iter::once(mailto.as_str())
        .chain(doc.links.iter().map(|link| link.url.as_str()))
        .chain(doc.projects.iter().filter_map(|entry| entry.url.as_deref()))
        .chain(
            doc.certifications
                .iter()
                .filter_map(|entry| entry.url.as_deref()),
        );
    check_links(&mut report, expected_links);
    Ok(report)
}

/// Audit a cover letter against its page limit, narrative, and supplied contact details.
pub fn audit_rendered_letter(
    bytes: &[u8],
    doc: &CoverLetter,
    language: Language,
    max_pages: u32,
) -> Result<AtsReport, AtsError> {
    let mut report = inspect_pdf(bytes, max_pages)?;
    let name = doc.name.resolve(language);
    let date = doc
        .date
        .as_ref()
        .map(|date| ("date", date.resolve(language)));
    let recipient = doc
        .recipient
        .as_ref()
        .map(|recipient| ("recipient", recipient.resolve(language)));
    let sections = [("sender name", name)]
        .into_iter()
        .chain(date)
        .chain(recipient)
        .chain([
            ("subject", doc.subject.resolve(language)),
            ("salutation", doc.salutation.resolve(language)),
        ])
        .map(|(label, value)| (label.to_owned(), value))
        .chain(doc.paragraphs.iter().enumerate().map(|(index, paragraph)| {
            (
                format!("paragraph {}", index + 1),
                paragraph.resolve(language),
            )
        }))
        .chain([
            ("closing".to_owned(), doc.closing.resolve(language)),
            ("signature".to_owned(), name),
        ]);
    check_letter_order(&mut report, sections);

    let contact = [
        (
            "location",
            doc.location
                .as_ref()
                .map(|location| location.resolve(language)),
        ),
        ("email", doc.email.as_deref()),
        ("phone", doc.phone.as_deref()),
    ];
    let link_labels = doc
        .links
        .iter()
        .map(|link| ("link label", link.label.resolve(language)));
    check_contact(
        &mut report,
        contact
            .into_iter()
            .filter_map(|(label, value)| value.map(|value| (label, value)))
            .chain(link_labels),
    );

    let mailto = doc.email.as_ref().map(|email| format!("mailto:{email}"));
    check_links(
        &mut report,
        mailto
            .as_deref()
            .into_iter()
            .chain(doc.links.iter().map(|link| link.url.as_str())),
    );
    Ok(report)
}

fn check_letter_order<'a>(
    report: &mut AtsReport,
    sections: impl IntoIterator<Item = (String, &'a str)>,
) {
    let text = format!(" {} ", normalize_whitespace(&report.extracted_text));
    let mut cursor = 0;
    for (label, value) in sections {
        let value = normalize_whitespace(value);
        let expected = format!(" {value} ");
        if let Some(position) = text[cursor..].find(&expected) {
            // Keep the trailing separator available for the next item.
            cursor += position + expected.len() - 1;
        } else if text.contains(&expected) {
            report.error(
                "READING_ORDER_BROKEN",
                format!("Expected the letter's {label} after the preceding content."),
            );
        } else {
            report.error(
                "MISSING_LETTER_TEXT",
                format!("Expected the letter's {label} in the extracted text."),
            );
        }
    }
}

fn check_links<'a>(report: &mut AtsReport, expected_links: impl IntoIterator<Item = &'a str>) {
    let mut seen = HashSet::new();
    for uri in expected_links.into_iter().filter(|uri| seen.insert(*uri)) {
        if !report.links.iter().any(|link| link == uri) {
            report.issue(
                "MISSING_LINK",
                AtsIssueSeverity::Warning,
                format!("Expected clickable URI {uri:?} was not found in the PDF annotations."),
            );
        }
    }
}

fn inspect_pdf(bytes: &[u8], max_pages: u32) -> Result<AtsReport, AtsError> {
    let invalid_pdf = |error: lopdf::Error| AtsError::InvalidPdf(error.to_string());
    let pdf = Document::load_mem(bytes).map_err(invalid_pdf)?;
    pdf.catalog()
        .and_then(|catalog| catalog.get_deref(b"Pages", &pdf)?.as_dict())
        .map_err(invalid_pdf)?;

    let pages = pdf.get_pages();
    let page_numbers: Vec<_> = pages.keys().copied().collect();
    let mut extracted_text = String::new();
    let mut extraction_failed = false;
    for chunk in pdf.extract_text_chunks(&page_numbers) {
        match chunk {
            Ok(text) => extracted_text.push_str(&text),
            Err(_) => extraction_failed = true,
        }
    }

    let mut report = AtsReport {
        passed: true,
        page_count: pages.len(),
        max_pages,
        character_count: extracted_text.chars().count(),
        extracted_text,
        links: extract_links(&pdf, pages.into_values()),
        issues: Vec::new(),
    };
    if !(1..=max_pages as usize).contains(&report.page_count) {
        report.error(
            "PAGE_LIMIT_EXCEEDED",
            format!(
                "PDF has {} pages; expected 1 to {max_pages}.",
                report.page_count
            ),
        );
    }
    if !report
        .extracted_text
        .chars()
        .any(|ch| !ch.is_whitespace() && !broken_character(ch))
    {
        report.error(
            "EMPTY_TEXT",
            "PDF has no readable text. Export searchable text rather than an image.",
        );
    }
    if extraction_failed || report.extracted_text.chars().any(broken_character) {
        report.error(
            "CORRUPTED_TEXT",
            "PDF text could not be decoded cleanly. Check the PDF's font encoding and text layer.",
        );
    }
    Ok(report)
}

fn broken_character(ch: char) -> bool {
    ch == '\u{fffd}' || (ch.is_control() && !matches!(ch, '\t' | '\r' | '\n'))
}

fn check_headings(report: &mut AtsReport, headings: &[&str]) {
    let positions: Vec<_> = headings
        .iter()
        .map(|heading| {
            report
                .extracted_text
                .lines()
                .position(|line| line.split_whitespace().eq(heading.split_whitespace()))
        })
        .collect();

    let mut last: Option<(usize, &str)> = None;
    for (&heading, position) in headings.iter().zip(positions) {
        match position {
            None => report.error(
                "MISSING_SECTION",
                format!("Expected section heading {heading:?} was not found as a standalone line."),
            ),
            Some(position) => {
                if let Some((previous, previous_heading)) = last
                    && position <= previous
                {
                    report.error(
                        "READING_ORDER_BROKEN",
                        format!("Section {heading:?} must follow {previous_heading:?} in extracted text."),
                    );
                } else {
                    last = Some((position, heading));
                }
            }
        }
    }
}

fn check_contact<'a>(
    report: &mut AtsReport,
    fields: impl IntoIterator<Item = (impl std::fmt::Display, &'a str)>,
) {
    let mut fields = fields.into_iter().peekable();
    if fields.peek().is_none() {
        return;
    }
    let text = normalize_whitespace(&report.extracted_text);
    for (label, expected) in fields {
        let value = normalize_whitespace(expected);
        if value.is_empty() || !text.contains(&value) {
            report.error(
                "MISSING_CONTACT",
                format!("Expected contact {label} was not found in the extracted text."),
            );
        }
    }
}

fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_links(pdf: &Document, pages: impl IntoIterator<Item = ObjectId>) -> Vec<String> {
    let mut seen = HashSet::new();
    pages
        .into_iter()
        .filter_map(|page| pdf.get_page_annotations(page).ok())
        .flatten()
        .filter_map(|annotation| {
            let action = annotation.get_deref(b"A", pdf).ok()?.as_dict().ok()?;
            let uri = action.get_deref(b"URI", pdf).ok()?.as_str().ok()?;
            std::str::from_utf8(uri).ok()
        })
        .filter(|uri| !uri.is_empty() && seen.insert(*uri))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter_text(text: &str) -> AtsReport {
        AtsReport {
            passed: true,
            page_count: 1,
            max_pages: 1,
            character_count: text.chars().count(),
            extracted_text: text.to_owned(),
            links: Vec::new(),
            issues: Vec::new(),
        }
    }

    #[test]
    fn letter_order_accepts_wrapped_repeated_passages_in_their_own_positions() {
        let mut report = letter_text(
            "Alex Example\nApplication\nFirst\npassage.\nFirst passage.\nRegards,\nAlex Example",
        );
        check_letter_order(
            &mut report,
            [
                ("sender", "Alex Example"),
                ("subject", "Application"),
                ("paragraph 1", "First passage."),
                ("paragraph 2", "First passage."),
                ("closing", "Regards,"),
                ("signature", "Alex Example"),
            ]
            .map(|(label, value)| (label.to_owned(), value)),
        );
        assert!(report.passed, "{:?}", report.issues);
    }

    #[test]
    fn letter_order_detects_moved_text_and_a_missing_second_name() {
        let mut report = letter_text("Alex Example\nSecond passage.\nFirst passage.\nRegards,");
        check_letter_order(
            &mut report,
            [
                ("sender", "Alex Example"),
                ("paragraph 1", "First passage."),
                ("paragraph 2", "Second passage."),
                ("closing", "Regards,"),
                ("signature", "Alex Example"),
            ]
            .map(|(label, value)| (label.to_owned(), value)),
        );
        assert!(!report.passed);
        assert_eq!(report.issues.len(), 2);
        assert!(
            report
                .issues
                .iter()
                .all(|issue| issue.code == "READING_ORDER_BROKEN")
        );
    }
}
