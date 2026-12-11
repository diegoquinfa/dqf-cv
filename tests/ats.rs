use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use dqf_cv::ats::{
    AtsError, AtsIssueSeverity, AtsReport, audit_pdf_bytes, audit_pdf_file, audit_rendered_cv,
};
use dqf_cv::domain::{CvDocument, Language, Link, LocalizedText};
use dqf_cv::render::render_pdf;
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, dictionary};

fn fixture() -> CvDocument {
    CvDocument::from_yaml(include_str!("fixtures/synthetic-cv.yaml")).unwrap()
}

fn pdf_with_lines(pages: &[&[&[u8]]]) -> Vec<u8> {
    let mut pdf = Document::with_version("1.4");
    let page_tree = pdf.new_object_id();
    // Explicit mappings make the corrupted glyphs deterministic across fonts.
    let unicode = pdf.add_object(Stream::new(
        dictionary! {},
        br#"/CIDInit /ProcSet findresource begin
12 dict begin
begincmap
/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
/CMapName /Test def
/CMapType 2 def
1 begincodespacerange
<00> <FF>
endcodespacerange
1 beginbfrange
<20> <7E> <0020>
endbfrange
2 beginbfchar
<80> <FFFD>
<81> <0001>
endbfchar
endcmap
CMapName currentdict /CMap defineresource pop
end
end"#
            .to_vec(),
    ));
    let font = pdf.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "ToUnicode" => unicode,
    });
    let mut kids = Vec::new();
    for lines in pages {
        let mut operations = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![40.into(), 730.into()]),
            Operation::new("TL", vec![18.into()]),
        ];
        for line in *lines {
            operations.push(Operation::new("Tj", vec![Object::string_literal(*line)]));
            operations.push(Operation::new("T*", vec![]));
        }
        operations.push(Operation::new("ET", vec![]));
        let content = Content { operations }.encode().unwrap();
        let contents = pdf.add_object(Stream::new(dictionary! {}, content));
        kids.push(pdf.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => page_tree,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            "Contents" => contents,
        }));
    }
    pdf.objects.insert(
        page_tree,
        dictionary! {
            "Type" => "Pages",
            "Count" => i64::try_from(kids.len()).unwrap(),
            "Kids" => kids.into_iter().map(Object::Reference).collect::<Vec<_>>(),
        }
        .into(),
    );
    let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => page_tree });
    pdf.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    bytes
}

fn assert_issue(report: &AtsReport, code: &str, severity: AtsIssueSeverity) {
    assert!(
        report.issues.iter().any(|issue| issue.code == code
            && issue.severity == severity
            && !issue.message.trim().is_empty()),
        "Expected {code} in {:?}",
        report.issues,
    );
}

#[test]
fn passes_one_page_english_and_spanish_cvs_with_clickable_links() {
    let mut doc = fixture();
    let certificate = "https://example.com/certificate";
    doc.certifications[0].url = Some(certificate.into());
    for language in [Language::En, Language::Es] {
        let rendered = render_pdf(&doc, language).unwrap();
        let report = audit_rendered_cv(&rendered.bytes, &doc, language).unwrap();
        assert!(report.passed, "{language:?}: {:?}", report.issues);
        assert_eq!(report.page_count, 1);
        assert_eq!(report.max_pages, doc.settings.max_pages);
        assert_eq!(
            report.character_count,
            report.extracted_text.chars().count()
        );
        assert!(report.character_count > 0);
        assert!(report.issues.is_empty(), "{:?}", report.issues);
        for url in [
            format!("mailto:{}", doc.email),
            doc.links[0].url.clone(),
            doc.projects[0].url.clone().unwrap(),
            certificate.into(),
        ] {
            assert!(report.links.contains(&url), "Missing {url}");
        }
        let mut text = report.extracted_text.as_str();
        for expected in [
            "Example Index",
            "example.com/index",
            "An offline index",
            "Indexes documents without a network connection",
        ] {
            let (_, rest) = text
                .split_once(expected)
                .unwrap_or_else(|| panic!("Missing {expected:?} in {text:?}"));
            text = rest;
        }
    }
}

#[test]
fn project_annotation_does_not_substitute_for_visible_link_text() {
    let expected = fixture();
    let mut rendered_doc = expected.clone();
    let project_url = rendered_doc.projects[0].url.take().unwrap();
    rendered_doc.links.push(Link {
        label: LocalizedText::Plain("Source code".into()),
        url: project_url.clone(),
    });
    let rendered = render_pdf(&rendered_doc, Language::En).unwrap();
    let no_project_url = audit_rendered_cv(&rendered.bytes, &rendered_doc, Language::En).unwrap();
    assert!(no_project_url.passed);
    assert!(no_project_url.issues.is_empty());

    let report = audit_rendered_cv(&rendered.bytes, &expected, Language::En).unwrap();
    assert!(report.passed);
    assert!(report.links.contains(&project_url));
    assert!(!report.extracted_text.contains("example.com/index"));
    assert_eq!(report.issues.len(), 1);
    assert_issue(&report, "MISSING_LINK_LABEL", AtsIssueSeverity::Warning);
}

#[test]
fn audits_the_localized_project_label_instead_of_the_derived_label() {
    let mut doc = fixture();
    doc.projects[0].url_label = Some(LocalizedText::Bilingual {
        es: "example.com/indice".into(),
        en: "example.com/search".into(),
    });
    let rendered = render_pdf(&doc, Language::Es).unwrap();
    let report = audit_rendered_cv(&rendered.bytes, &doc, Language::Es).unwrap();
    assert!(report.passed);
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    assert!(report.extracted_text.contains("example.com/indice"));
    assert!(!report.extracted_text.contains("example.com/index"));
    assert!(report.links.contains(doc.projects[0].url.as_ref().unwrap()));
}

#[test]
fn visible_project_label_does_not_substitute_for_its_annotation_target() {
    let mut expected = fixture();
    let rendered = render_pdf(&expected, Language::En).unwrap();
    let other_target = "https://www.example.com/index/";
    expected.projects[0].url = Some(other_target.into());
    let report = audit_rendered_cv(&rendered.bytes, &expected, Language::En).unwrap();
    assert!(report.passed);
    assert!(report.extracted_text.contains("example.com/index"));
    assert!(!report.links.iter().any(|uri| uri == other_target));
    assert_eq!(report.issues.len(), 1);
    assert_issue(&report, "MISSING_LINK", AtsIssueSeverity::Warning);
}

#[test]
fn enforces_both_page_count_bounds_and_uses_the_document_limit() {
    let mut doc = fixture();
    doc.experience = (0..12).flat_map(|_| doc.experience.clone()).collect();
    for entry in &mut doc.experience {
        entry.id = None;
    }
    let rendered = render_pdf(&doc, Language::En).unwrap();
    assert!(rendered.page_count > 1);

    let report = audit_rendered_cv(&rendered.bytes, &doc, Language::En).unwrap();
    assert!(!report.passed);
    assert_eq!(report.page_count, rendered.page_count);
    assert_eq!(report.max_pages, 1);
    assert_issue(&report, "PAGE_LIMIT_EXCEEDED", AtsIssueSeverity::Error);

    doc.settings.max_pages = u32::try_from(rendered.page_count).unwrap();
    let report = audit_rendered_cv(&rendered.bytes, &doc, Language::En).unwrap();
    assert!(report.passed, "{:?}", report.issues);
    assert_eq!(report.max_pages, doc.settings.max_pages);

    let zero = audit_pdf_bytes(&pdf_with_lines(&[]), 1, &[], &[]).unwrap();
    assert!(!zero.passed);
    assert_eq!(zero.page_count, 0);
    assert_issue(&zero, "PAGE_LIMIT_EXCEEDED", AtsIssueSeverity::Error);
}

#[test]
fn rejects_a_page_without_readable_text() {
    let report = audit_pdf_bytes(&pdf_with_lines(&[&[]]), 1, &[], &[]).unwrap();
    assert!(!report.passed);
    assert_eq!(report.page_count, 1);
    assert!(report.extracted_text.trim().is_empty());
    assert_issue(&report, "EMPTY_TEXT", AtsIssueSeverity::Error);
}

#[test]
fn rejects_replacement_and_broken_control_characters_in_text() {
    for (line, broken) in [
        (b"Readable with a replacement \x80".as_slice(), '\u{fffd}'),
        (b"Readable with a control \x81".as_slice(), '\u{0001}'),
    ] {
        let bytes = pdf_with_lines(&[&[line]]);
        let report = audit_pdf_bytes(&bytes, 1, &[], &[]).unwrap();
        assert!(report.extracted_text.contains(broken), "{broken:?}");
        assert!(!report.passed);
        assert_issue(&report, "CORRUPTED_TEXT", AtsIssueSeverity::Error);
    }
}

#[test]
fn verifies_standalone_headings_in_extracted_order_and_contact_text() {
    let bytes = pdf_with_lines(&[&[
        b"Alex Example",
        b"Education",
        b"Summary",
        b"Experience is mentioned only in prose.",
    ]]);
    let report = audit_pdf_bytes(
        &bytes,
        1,
        &["Summary", "Experience", "Education"],
        &["Alex Example", "alex@example.com", "+1 202-555-0142"],
    )
    .unwrap();
    assert!(!report.passed);
    assert_issue(&report, "MISSING_SECTION", AtsIssueSeverity::Error);
    assert_issue(&report, "READING_ORDER_BROKEN", AtsIssueSeverity::Error);
    assert_issue(&report, "MISSING_CONTACT", AtsIssueSeverity::Error);
    assert_eq!(
        report
            .issues
            .iter()
            .filter(|issue| issue.code == "MISSING_CONTACT")
            .count(),
        2,
    );
}

#[test]
fn missing_expected_annotations_only_warn_and_empty_sections_are_not_expected() {
    let mut doc = fixture();
    doc.projects.clear();
    doc.certifications.clear();
    let mut expected = doc.clone();
    expected.links[0].url = "https://example.com/not-linked".into();
    let rendered = render_pdf(&doc, Language::En).unwrap();
    let report = audit_rendered_cv(&rendered.bytes, &expected, Language::En).unwrap();
    assert!(report.passed, "{:?}", report.issues);
    assert_eq!(report.issues.len(), 1);
    assert_issue(&report, "MISSING_LINK", AtsIssueSeverity::Warning);
    assert!(report.links.contains(&doc.links[0].url));
    assert!(!report.links.contains(&expected.links[0].url));
}

#[test]
fn rejects_invalid_pdf_bytes() {
    assert!(matches!(
        audit_pdf_bytes(b"this is not a PDF", 1, &[], &[]),
        Err(AtsError::InvalidPdf(_))
    ));
}

#[test]
fn optionally_cross_checks_a_local_example_without_embedding_personal_data() {
    let path = Path::new("examples/cv_diego_quintana_en.pdf");
    if !path.is_file() {
        return;
    }
    let report = audit_pdf_file(path, 1).unwrap();
    assert!(report.passed, "The optional local example did not pass");
    assert_eq!(report.page_count, 1);
    assert!(report.character_count > 0);

    let output = match Command::new("pdftotext").arg(path).arg("-").output() {
        Err(error) if error.kind() == ErrorKind::NotFound => return,
        result => result.unwrap(),
    };
    assert!(output.status.success(), "pdftotext cross-check failed");
    let reference = String::from_utf8(output.stdout).unwrap();
    // The engines can differ on line breaks and how adjacent runs are joined.
    for (actual, expected) in [
        (report.extracted_text.as_str(), reference.as_str()),
        (reference.as_str(), report.extracted_text.as_str()),
    ] {
        let expected: std::collections::HashSet<_> = expected.split_whitespace().collect();
        let words: Vec<_> = actual.split_whitespace().collect();
        let matching = words.iter().filter(|word| expected.contains(*word)).count();
        assert!(
            !words.is_empty() && matching * 10 >= words.len() * 9,
            "Matched {matching}/{} words across the two extractors",
            words.len()
        );
    }
}
