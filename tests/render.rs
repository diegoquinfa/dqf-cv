use dqf_cv::domain::{CvDocument, CvLanguage, Font, Language, LocalizedText};
use dqf_cv::render::{RenderError, render_pdf};
use lopdf::{Document, ObjectId};

fn fixture() -> CvDocument {
    CvDocument::from_yaml(include_str!("fixtures/synthetic-cv.yaml")).unwrap()
}

fn one_page(doc: &CvDocument, language: Language) -> (Document, ObjectId, String) {
    let rendered = render_pdf(doc, language).unwrap();
    assert!(rendered.bytes.starts_with(b"%PDF-"));
    assert_eq!(rendered.page_count, 1);
    let pdf = Document::load_mem(&rendered.bytes).unwrap();
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 1);
    let text = pdf
        .extract_text(&[1])
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (pdf, pages[&1], text)
}

fn assert_order(mut text: &str, expected: &[&str]) {
    for needle in expected {
        let (_, rest) = text
            .split_once(needle)
            .unwrap_or_else(|| panic!("Missing {needle:?} in remaining text: {text:?}"));
        text = rest;
    }
}

#[test]
fn english_cv_has_letter_size_clickable_contact_and_linear_text() {
    let (pdf, page, text) = one_page(&fixture(), Language::En);
    let media_box = pdf
        .get_dictionary(page)
        .unwrap()
        .get(b"MediaBox")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(
        media_box
            .iter()
            .map(|value| value.as_float().unwrap())
            .collect::<Vec<_>>(),
        [0.0, 0.0, 612.0, 792.0]
    );
    let uris: Vec<_> = pdf
        .get_page_annotations(page)
        .unwrap()
        .into_iter()
        .map(|annotation| {
            assert_eq!(
                annotation.get(b"Subtype").unwrap().as_name().unwrap(),
                b"Link"
            );
            annotation
                .get(b"A")
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"URI")
                .unwrap()
                .as_str()
                .unwrap()
        })
        .collect();
    for uri in [
        "mailto:alex@example.com",
        "https://example.com/work",
        "https://example.com/index",
    ] {
        assert!(
            uris.contains(&uri.as_bytes()),
            "Missing URL {uri}: {uris:?}"
        );
    }
    assert_order(
        &text,
        &[
            "Alex Example",
            "Software Engineer",
            "Example City",
            "alex@example.com",
            "+1 202-555-0142",
            "Portfolio",
            "Summary",
            "I build tools",
            "Experience",
            "Engineer",
            "Example Labs",
            "Nov 2025 – Present",
            "Remote",
            "Wrote a library",
            "Example Works",
            "Feb 2024 – Oct 2025",
            "Volunteer",
            "Technical Skills",
            "Developer tooling: Rust",
            "Databases and infrastructure: PostgreSQL",
            "Spoken presentations: Conference talks",
            "Education",
            "Computer Science",
            "Example University",
            "Jun 2023",
            "Languages",
            "English: Fluent",
            "Projects",
            "Example Index",
            "An offline index",
            "Certifications",
            "Example Certificate",
            "Aug 2024",
            "Example Academy",
        ],
    );
}

#[test]
fn spanish_cv_localizes_headings_dates_and_skills_and_joins_languages_inline() {
    let mut doc = fixture();
    doc.languages.push(CvLanguage {
        name: LocalizedText::Bilingual {
            es: "Español".into(),
            en: "Spanish".into(),
        },
        level: LocalizedText::Plain("Native".into()),
    });
    let (_, _, text) = one_page(&doc, Language::Es);
    assert_order(
        &text,
        &[
            "Ingeniera de software",
            "Resumen",
            "Construyo herramientas",
            "Experiencia",
            "Ingeniera",
            "Example Labs",
            "Nov. 2025 – Actualidad",
            "Remoto",
            "Escribí una biblioteca",
            "Feb. 2024 – Oct. 2025",
            "Habilidades técnicas",
            "Developer tooling: Rust",
            "Bases de datos e infraestructura: PostgreSQL",
            "Spoken presentations: Conference talks",
            "Educación",
            "Informática",
            "Jun. 2023",
            "Idiomas",
            "English: Fluent | Español: Native",
            "Proyectos",
            "Certificaciones",
            "Ago. 2024",
        ],
    );
    for english_only in ["Present", "Technical Skills", "Computer Science"] {
        assert!(!text.contains(english_only), "{text}");
    }
}

#[test]
fn selected_liberation_family_is_used_in_pdf() {
    let mut doc = fixture();
    for (font, family) in [
        (Font::Serif, "LiberationSerif"),
        (Font::Sans, "LiberationSans"),
    ] {
        doc.settings.font = font;
        let (pdf, page, _) = one_page(&doc, Language::En);
        let fonts = pdf.get_page_fonts(page).unwrap();
        assert!(!fonts.is_empty());
        for font in fonts.values() {
            let name = font.get(b"BaseFont").unwrap().as_name().unwrap();
            assert!(String::from_utf8_lossy(name).contains(family), "{name:?}");
        }
    }
}

#[test]
fn optional_sections_are_omitted_independently() {
    let mut doc = fixture();
    let projects = std::mem::take(&mut doc.projects);
    let (_, _, text) = one_page(&doc, Language::En);
    assert!(!text.contains("Projects"));
    assert!(!text.contains("Example Index"));
    assert_order(&text, &["Certifications", "Example Certificate"]);

    doc.certifications.clear();
    let (_, _, text) = one_page(&doc, Language::En);
    assert!(!text.contains("Projects"));
    assert!(!text.contains("Certifications"));
    assert!(!text.contains("Example Certificate"));

    doc.projects = projects;
    let (_, _, text) = one_page(&doc, Language::En);
    assert_order(&text, &["Projects", "Example Index"]);
    assert!(!text.contains("Certifications"));
}

#[test]
fn render_validates_in_memory_documents() {
    let mut doc = fixture();
    doc.email.clear();
    let error = render_pdf(&doc, Language::En).unwrap_err();
    assert!(matches!(error, RenderError::InvalidDocument(_)));
    assert!(error.to_string().contains("email"));
}

#[test]
fn user_text_is_not_evaluated_as_typst() {
    let mut doc = fixture();
    doc.summary = LocalizedText::Plain(r#"Literal #strong("text") [brackets] \ path"#.into());
    let (_, _, text) = one_page(&doc, Language::En);
    assert_order(
        &text,
        &[
            "Summary",
            r#"Literal #strong("text") [brackets] \ path"#,
            "Experience",
        ],
    );
}
