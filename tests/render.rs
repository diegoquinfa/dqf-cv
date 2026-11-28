use dqf_cv::domain::{CvDocument, CvLanguage, Font, Language, Link, LocalizedText};
use dqf_cv::render::{RenderError, render_pdf};
use lopdf::{Document, Object, ObjectId};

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
            "Example Labs Example City | Remote",
            "Engineer Nov 2025 – Present",
            "Wrote a library",
            "Example Works",
            "Feb 2024 – Oct 2025",
            "Volunteer",
            "Technical Skills",
            "Developer tooling: Rust",
            "Databases and infrastructure: PostgreSQL",
            "Spoken presentations: Conference talks",
            "Education",
            "Example University",
            "Computer Science Jun 2023",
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
fn visible_contact_urls_stay_whole_when_the_contact_row_wraps() {
    let mut doc = fixture();
    doc.location = LocalizedText::Plain("Example City, Example Region, Example Country".into());
    let labels = [
        "portfolio.example.com",
        "github.com/very-long-synthetic-handle",
        "linkedin.com/in/very-long-synthetic-handle",
    ];
    doc.links = labels
        .into_iter()
        .map(|label| Link {
            label: LocalizedText::Plain(label.into()),
            url: format!("https://{label}"),
        })
        .collect();
    let (_, _, text) = one_page(&doc, Language::En);
    assert_order(&text, &labels);
}

#[test]
fn harvard_places_company_and_institution_above_role_and_degree() {
    let mut doc = fixture();
    doc.education[0].location = Some(LocalizedText::Plain("Campus City".into()));
    doc.education[0].end.as_mut().unwrap().month = None;
    let (pdf, page, _) = one_page(&doc, Language::En);
    let fonts = pdf.get_page_fonts(page).unwrap();
    let mut font = None;
    let mut position = (0.0, 0.0);
    let mut transform = (1.0, 1.0, 0.0, 0.0);
    let mut stack = Vec::new();
    let mut runs = Vec::new();
    for op in pdf.get_and_decode_page_content(page).unwrap().operations {
        let value = |index: usize| op.operands[index].as_float().unwrap();
        match op.operator.as_str() {
            "q" => stack.push(transform),
            "Q" => transform = stack.pop().unwrap(),
            "cm" => {
                // Typst positions text via graphics transforms, not just text matrices.
                let (sx, sy, x, y) = transform;
                assert_eq!((value(1), value(2)), (0.0, 0.0));
                transform = (
                    sx * value(0),
                    sy * value(3),
                    x + sx * value(4),
                    y + sy * value(5),
                );
            }
            "Tf" => font = Some(fonts[op.operands[0].as_name().unwrap()]),
            "Tm" => {
                let (sx, sy, x, y) = transform;
                position = (x + sx * value(4), y + sy * value(5));
            }
            "TJ" | "Tj" => {
                let font = font.unwrap();
                let encoding = font.get_font_encoding(&pdf).unwrap();
                let parts = match op.operands.as_slice() {
                    [Object::Array(parts)] => parts,
                    parts => parts,
                };
                let text: String = parts
                    .iter()
                    .filter_map(|part| part.as_str().ok())
                    .map(|bytes| Document::decode_text(&encoding, bytes).unwrap())
                    .collect();
                let font_name = font.get(b"BaseFont").unwrap().as_name().unwrap();
                let font_name = std::str::from_utf8(font_name).unwrap();
                runs.push((text, position, font_name));
            }
            _ => {}
        }
    }
    let run = |needle: &str| {
        runs.iter()
            .find(|(text, _, _)| text == needle)
            .unwrap_or_else(|| panic!("missing text run {needle:?}: {runs:?}"))
    };
    for (upper_left, upper_right, lower_left, lower_right) in [
        (
            "Example Labs",
            "Example City | Remote",
            "Engineer",
            "Nov 2025 – Present",
        ),
        (
            "Example University",
            "Campus City",
            "Computer Science",
            "2023",
        ),
    ] {
        let (_, (ul_x, ul_y), ul_font) = run(upper_left);
        let (_, (ur_x, ur_y), _) = run(upper_right);
        let (_, (ll_x, ll_y), ll_font) = run(lower_left);
        let (_, (lr_x, lr_y), _) = run(lower_right);
        assert!(
            (ul_y - ur_y).abs() < 0.1,
            "{upper_left} and {upper_right} must share a row"
        );
        assert!(
            (ll_y - lr_y).abs() < 0.1,
            "{lower_left} and {lower_right} must share a row"
        );
        assert!(
            ul_y - ll_y >= 11.5,
            "{upper_left} must leave readable vertical clearance above {lower_left} (got {:.2}pt)",
            ul_y - ll_y
        );
        assert!(ur_x > ul_x && lr_x > ll_x);
        assert!(ul_font.contains("Bold"), "{ul_font}");
        assert!(ll_font.contains("Italic"), "{ll_font}");
    }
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
            "Example Labs Example City | Remoto",
            "Ingeniera Nov. 2025 – Actualidad",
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
fn education_details_render_in_order_and_in_the_selected_language() {
    let yaml = include_str!("fixtures/synthetic-cv.yaml").replace(
        "languages:\n",
        concat!(
            "    description: { es: Formación práctica, en: Practical training }\n",
            "    bullets: [{ es: Proyecto de software, en: Software project }, Hackathon]\n",
            "languages:\n",
        ),
    );
    let doc = CvDocument::from_yaml(&yaml).unwrap();
    for (language, degree, description, bullet, languages, other_description, other_bullet) in [
        (
            Language::En,
            "Computer Science Jun 2023",
            "Practical training",
            "Software project",
            "Languages",
            "Formación práctica",
            "Proyecto de software",
        ),
        (
            Language::Es,
            "Informática Jun. 2023",
            "Formación práctica",
            "Proyecto de software",
            "Idiomas",
            "Practical training",
            "Software project",
        ),
    ] {
        let (_, _, text) = one_page(&doc, language);
        assert_order(
            &text,
            &[degree, description, bullet, "Hackathon", languages],
        );
        assert!(!text.contains(other_description), "{text}");
        assert!(!text.contains(other_bullet), "{text}");
    }
}

#[test]
fn empty_education_details_leave_the_default_layout_unchanged() {
    let yaml = include_str!("fixtures/synthetic-cv.yaml").replace(
        "languages:\n",
        "    description: null\n    bullets: []\nlanguages:\n",
    );
    let doc = CvDocument::from_yaml(&yaml).unwrap();
    let (legacy, legacy_page, _) = one_page(&fixture(), Language::En);
    let (empty, empty_page, text) = one_page(&doc, Language::En);
    assert!(text.contains("Example University Computer Science Jun 2023 Languages"));
    assert_eq!(
        empty.get_page_content(empty_page),
        legacy.get_page_content(legacy_page)
    );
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
