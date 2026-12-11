use dqf_cv::domain::{
    CvDocument, CvVariant, DateRange, DomainError, Font, Language, Section, Settings,
};

const MASTER: &str = include_str!("fixtures/synthetic-cv.yaml");
const PROJECT_URL: &str = "    url: \"https://example.com/index\"\n";

#[test]
fn derives_short_project_url_labels_without_changing_the_destination() {
    for (url, label) in [
        ("https://github.com/a/b", "github.com/a/b"),
        ("https://www.example.com/x/", "example.com/x"),
        ("http://example.com", "example.com"),
    ] {
        let yaml = MASTER.replace(PROJECT_URL, &format!("    url: {url}\n"));
        let doc = CvDocument::from_yaml(&yaml).unwrap();
        let project = &doc.projects[0];
        assert_eq!(project.visible_url_label(Language::En), Some(label));
        assert_eq!(project.url.as_deref(), Some(url));
        assert!(
            serde_json::to_value(project)
                .unwrap()
                .get("url_label")
                .is_none()
        );
    }
}

#[test]
fn project_url_label_overrides_the_derived_label_in_each_language() {
    let yaml = MASTER.replace(
        PROJECT_URL,
        &format!(
            "{PROJECT_URL}    url_label: {{ es: example.com/indice, en: example.com/search }}\n"
        ),
    );
    let doc = CvDocument::from_yaml(&yaml).unwrap();
    let project = &doc.projects[0];
    assert_eq!(
        project.visible_url_label(Language::Es),
        Some("example.com/indice")
    );
    assert_eq!(
        project.visible_url_label(Language::En),
        Some("example.com/search")
    );
    assert_eq!(project.url.as_deref(), Some("https://example.com/index"));
}

#[test]
fn rejects_project_url_label_without_a_url() {
    let yaml = MASTER.replace(PROJECT_URL, "    url_label: example.com/index\n");
    let error = CvDocument::from_yaml(&yaml).unwrap_err();
    assert!(matches!(
        error,
        DomainError::InvalidField { ref path, .. } if path == "projects[0].url_label"
    ));
    assert_eq!(error.to_string(), "projects[0].url_label: requires url");
}

#[test]
fn validates_project_url_label_in_both_languages() {
    let yaml = MASTER.replace(
        PROJECT_URL,
        &format!("{PROJECT_URL}    url_label: {{ es: ' ', en: example.com/index }}\n"),
    );
    let error = CvDocument::from_yaml(&yaml).unwrap_err();
    assert_eq!(
        error.to_string(),
        "projects[0].url_label.es: must not be blank"
    );
}

fn with_education_details(fields: &str) -> String {
    MASTER.replace("languages:\n", &format!("{fields}languages:\n"))
}

#[test]
fn parses_education_details_and_omits_unset_defaults_on_serialization() {
    let yaml = with_education_details(concat!(
        "    description: { es: Formación práctica, en: Practical training }\n",
        "    bullets: [Hackathon, { es: Proyecto de software, en: Software project }]\n",
    ));
    let cv = CvDocument::from_yaml(&yaml).unwrap();
    let details = serde_json::to_value(&cv.education[0]).unwrap();
    assert_eq!(
        details["description"],
        serde_json::json!({"es": "Formación práctica", "en": "Practical training"})
    );
    assert_eq!(
        details["bullets"],
        serde_json::json!(["Hackathon", {"es": "Proyecto de software", "en": "Software project"}])
    );

    let legacy = CvDocument::from_yaml(MASTER).unwrap();
    let empty = CvDocument::from_yaml(&with_education_details(
        "    description: null\n    bullets: []\n",
    ))
    .unwrap();
    assert_eq!(legacy, empty);
    let serialized = serde_json::to_value(&empty.education[0]).unwrap();
    assert!(serialized.get("description").is_none());
    assert!(serialized.get("bullets").is_none());
}

#[test]
fn rejects_blank_education_details_with_localized_field_paths() {
    for (fields, path) in [
        ("    description: '  '\n", "education[0].description"),
        (
            "    description: { es: Formación práctica, en: '  ' }\n",
            "education[0].description.en",
        ),
        ("    bullets: ['  ']\n", "education[0].bullets[0]"),
        (
            "    bullets: [Hackathon, { es: '  ', en: Software project }]\n",
            "education[0].bullets[1].es",
        ),
    ] {
        let error = CvDocument::from_yaml(&with_education_details(fields)).unwrap_err();
        assert_eq!(error.to_string(), format!("{path}: must not be blank"));
    }
}

#[test]
fn exports_optional_localized_education_fields_in_master_schema() {
    let document = serde_json::to_value(CvDocument::json_schema()).unwrap();
    let education = &document["$defs"]["Education"];
    assert_eq!(
        education["required"],
        serde_json::json!(["institution", "degree"])
    );
    let properties = &education["properties"];
    let description = properties["description"]["anyOf"].as_array().unwrap();
    assert!(
        description
            .iter()
            .any(|choice| choice["$ref"] == "#/$defs/LocalizedText")
    );
    assert!(description.iter().any(|choice| choice["type"] == "null"));
    assert_eq!(properties["bullets"]["type"], "array");
    assert_eq!(
        properties["bullets"]["items"]["$ref"],
        "#/$defs/LocalizedText"
    );
}

#[test]
fn parses_ordered_skill_groups_with_localized_titles_and_optional_ids() {
    use Language::{En, Es};
    let cv = CvDocument::from_yaml(MASTER).unwrap();
    assert_eq!(cv.skills[0].id.as_deref(), Some("tooling"));
    assert_eq!(cv.skills[0].category.resolve(Es), "Developer tooling");
    assert_eq!(cv.skills[0].items[0].resolve(En), "Rust");
    assert_eq!(cv.skills[1].id.as_deref(), Some("databases"));
    assert_eq!(
        cv.skills[1].category.resolve(En),
        "Databases and infrastructure"
    );
    assert_eq!(
        cv.skills[1].category.resolve(Es),
        "Bases de datos e infraestructura"
    );
    assert_eq!(cv.skills[1].items[0].resolve(Es), "PostgreSQL");
    assert_eq!(cv.skills[2].id, None);
}

#[test]
fn filters_ordered_skill_groups_without_changing_experience_or_master() {
    let master = CvDocument::from_yaml(MASTER).unwrap();
    let original = master.clone();
    let variant = CvVariant::from_yaml("filter: { skill_ids: [databases, tooling] }").unwrap();
    let result = variant.apply(&master).unwrap();
    assert_eq!(result.experience, original.experience);
    assert_eq!(result.skills, original.skills[..2]);
    assert_eq!(master, original);

    let variant = CvVariant::from_yaml(
        "filter: { skill_ids: [new] }\nskills:\n  - { id: other, category: Other, items: [] }\n  - { id: new, category: New, items: [Linux] }\n",
    )
    .unwrap();
    let result = variant.apply(&master).unwrap();
    assert_eq!(
        serde_json::to_value(&result.skills).unwrap(),
        serde_json::json!([{"id": "new", "category": "New", "items": ["Linux"]}])
    );
    assert_eq!(master, original);
}

#[test]
fn rejects_duplicate_skill_group_ids_in_variant() {
    let yaml = "skills:\n  - { id: systems, category: Systems, items: [Linux] }\n  - { id: systems, category: Storage, items: [PostgreSQL] }\n";
    let error = CvVariant::from_yaml(yaml).unwrap_err();
    assert_eq!(error.to_string(), "skills[1].id: duplicate skill group id");
}

#[test]
fn parses_full_bilingual_yaml_with_defaults() {
    use Language::{En, Es};
    let cv = CvDocument::from_yaml(MASTER).unwrap();
    assert_eq!(cv.name.resolve(En), "Alex Example");
    assert_eq!(cv.name.resolve(Es), "Alex Example");
    assert_eq!(cv.headline.resolve(En), "Software Engineer");
    assert_eq!(cv.headline.resolve(Es), "Ingeniera de software");
    assert_eq!(cv.location.resolve(Es), "Example City");
    assert_eq!(cv.email, "alex@example.com");
    assert_eq!(cv.phone, "+1 202-555-0142");
    assert_eq!(cv.links[0].label.resolve(En), "Portfolio");
    assert_eq!(cv.links[0].url, "https://example.com/work");
    assert_eq!(cv.summary.resolve(En), "I build tools");
    assert_eq!(
        cv.experience[0].company.as_ref().unwrap().resolve(En),
        "Example Labs"
    );
    assert_eq!(
        cv.experience[0].role.as_ref().unwrap().resolve(Es),
        "Ingeniera"
    );
    assert_eq!(
        cv.experience[0].location.as_ref().unwrap().resolve(En),
        "Example City"
    );
    assert_eq!(
        cv.experience[0].work_mode.as_ref().unwrap().resolve(En),
        "Remote"
    );
    assert_eq!(
        cv.experience[0].bullets[0].resolve(Es),
        "Escribí una biblioteca"
    );
    assert!(cv.experience[2].id.is_none());
    assert!(cv.experience[2].tags.is_empty());
    assert!(cv.experience[2].bullets.is_empty());
    assert_eq!(
        cv.education[0].institution.resolve(En),
        "Example University"
    );
    assert_eq!(cv.education[0].degree.resolve(Es), "Informática");
    assert_eq!(cv.languages[0].level.resolve(En), "Fluent");
    assert_eq!(cv.projects[0].name.resolve(En), "Example Index");
    assert_eq!(cv.certifications[0].name.resolve(En), "Example Certificate");
    assert_eq!(cv.settings, Settings::default());
    assert_eq!(cv.settings.max_pages, 1);
    assert_eq!(cv.settings.font, Font::Serif);

    let minimal = MASTER.split_once("projects:").unwrap().0;
    let cv = CvDocument::from_yaml(&format!("{minimal}settings: {{ font: sans }}\n")).unwrap();
    assert!(cv.projects.is_empty());
    assert!(cv.certifications.is_empty());
    assert_eq!(
        cv.settings,
        Settings {
            max_pages: 1,
            font: Font::Sans
        }
    );
}

#[test]
fn formats_date_ranges_and_section_headings_per_language() {
    use Language::{En, Es};
    let cv = CvDocument::from_yaml(MASTER).unwrap();
    let current = DateRange {
        start: cv.experience[0].start.unwrap(),
        end: None,
    };
    assert_eq!(current.format(En).unwrap(), "Nov 2025 – Present");
    assert_eq!(current.format(Es).unwrap(), "Nov. 2025 – Actualidad");
    let previous = DateRange {
        start: cv.experience[1].start.unwrap(),
        end: cv.experience[1].end,
    };
    assert_eq!(previous.format(En).unwrap(), "Feb 2024 – Oct 2025");
    assert_eq!(previous.format(Es).unwrap(), "Feb. 2024 – Oct. 2025");

    for (section, en, es) in [
        (Section::Summary, "Summary", "Resumen"),
        (Section::Experience, "Experience", "Experiencia"),
        (Section::Skills, "Technical Skills", "Habilidades técnicas"),
        (Section::Education, "Education", "Educación"),
        (Section::Languages, "Languages", "Idiomas"),
        (Section::Projects, "Projects", "Proyectos"),
        (Section::Certifications, "Certifications", "Certificaciones"),
    ] {
        assert_eq!(section.heading(En), en);
        assert_eq!(section.heading(Es), es);
    }
}

#[test]
fn accepts_mixed_precision_in_the_same_year_but_rejects_earlier_end_years() {
    let start = "year: 2024, month: 2";
    let end = "year: 2025, month: 10";
    for (start_date, end_date, expected) in [
        ("year: 2025, month: 2", "year: 2025", "Feb 2025 – 2025"),
        ("year: 2025", "year: 2025, month: 2", "2025 – Feb 2025"),
    ] {
        let yaml = MASTER.replace(start, start_date).replace(end, end_date);
        let cv = CvDocument::from_yaml(&yaml).unwrap();
        let entry = &cv.experience[1];
        assert_eq!(
            DateRange {
                start: entry.start.unwrap(),
                end: entry.end,
            }
            .format(Language::En)
            .unwrap(),
            expected
        );
    }

    for (start_date, end_date) in [
        ("year: 2025", "year: 2024"),
        ("year: 2025, month: 2", "year: 2024"),
        ("year: 2025", "year: 2024, month: 12"),
    ] {
        let yaml = MASTER.replace(start, start_date).replace(end, end_date);
        assert_eq!(
            CvDocument::from_yaml(&yaml).unwrap_err().to_string(),
            "experience[1].end: must not precede start"
        );
    }
}

#[test]
fn rejects_invalid_yaml_and_reports_semantic_field_paths() {
    for (from, to, expected) in [
        ("email:", "emali:", "unknown field `emali`"),
        ("phone: \"+1 202-555-0142\"\n", "", "missing field `phone`"),
        (
            "es: Ingeniera de software, ",
            "",
            "missing field `es` at line 2",
        ),
        (
            "en: Software Engineer",
            "en: Software Engineer, fr: Ingénieure",
            "unknown field `fr`",
        ),
        (
            "es: Ingeniera de software",
            "es: '  '",
            "headline.es: must not be blank",
        ),
        ("alex@example.com", "not-an-email", "email:"),
        ("+1 202-555-0142", "invalid", "phone:"),
        ("https://example.com/work", "file:///work", "links[0].url:"),
        (
            "month: 11",
            "month: 13",
            "experience[0].start.month: must be between 1 and 12",
        ),
        (
            "year: 2025, month: 10",
            "year: 2023, month: 10",
            "experience[1].end: must not precede start",
        ),
        ("id: previous", "id: current", "experience[1].id: duplicate"),
        ("Rust]", "' ']", "skills[0].items[0]: must not be blank"),
        (
            "id: databases",
            "id: tooling",
            "skills[1].id: duplicate skill group id",
        ),
        (
            "id: databases",
            "id: ' '",
            "skills[1].id: must not be blank",
        ),
        (
            "es: Bases de datos e infraestructura",
            "es: ' '",
            "skills[1].category.es: must not be blank",
        ),
    ] {
        let error = CvDocument::from_yaml(&MASTER.replace(from, to))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(expected),
            "{error:?} does not contain {expected:?}"
        );
    }
    let error =
        CvDocument::from_yaml(&format!("{MASTER}settings: {{ max_pages: 0 }}")).unwrap_err();
    assert_eq!(error.to_string(), "settings.max_pages: must be at least 1");
    let error =
        CvDocument::from_yaml(&format!("{MASTER}settings: {{ font: cursive }}")).unwrap_err();
    assert!(error.to_string().contains("unknown variant `cursive`"));
    assert!(
        CvDocument::from_yaml("[")
            .unwrap_err()
            .to_string()
            .contains("YAML")
    );
}

#[test]
fn applies_selective_variant_without_mutating_the_master() {
    use Language::{En, Es};
    let master = CvDocument::from_yaml(&format!(
        "{MASTER}settings: {{ max_pages: 2, font: sans }}\n"
    ))
    .unwrap();
    let original = master.clone();
    let variant = CvVariant::from_yaml(
        r#"
filter:
  ids: [current]
  tags: [backend]
headline: Backend Engineer
summary: { es: Resumen personalizado, en: Custom summary }
skills:
  - { category: Systems, items: [Rust] }
experience_bullets:
  current:
    - Revised bullet
settings:
  max_pages: 3
"#,
    )
    .unwrap();
    let result = variant.apply(&master).unwrap();
    assert_eq!(master, original);
    assert_eq!(result.headline.resolve(Es), "Backend Engineer");
    assert_eq!(result.summary.resolve(En), "Custom summary");
    assert_eq!(result.summary.resolve(Es), "Resumen personalizado");
    assert_eq!(result.skills.len(), 1);
    assert_eq!(result.skills[0].category.resolve(En), "Systems");
    assert_eq!(result.skills[0].items[0].resolve(En), "Rust");
    assert_eq!(result.experience.len(), 1);
    assert_eq!(result.experience[0].id.as_deref(), Some("current"));
    assert_eq!(result.experience[0].company, original.experience[0].company);
    assert_eq!(
        result.experience[0].bullets[0].resolve(En),
        "Revised bullet"
    );
    assert_eq!(
        result.settings,
        Settings {
            max_pages: 3,
            font: Font::Sans
        }
    );
    assert_eq!(result.name, original.name);
    assert_eq!(result.education, original.education);

    let variant =
        CvVariant::from_yaml("filter: { tags: [backend] }\nsettings: { font: serif }\n").unwrap();
    let result = variant.apply(&master).unwrap();
    assert_eq!(result.experience, original.experience[..2]);
    assert_eq!(
        result.settings,
        Settings {
            max_pages: 2,
            font: Font::Serif
        }
    );
    let variant = CvVariant::from_yaml("filter: { ids: [previous] }").unwrap();
    assert_eq!(
        variant.apply(&master).unwrap().experience,
        original.experience[1..2]
    );
    assert_eq!(
        CvVariant::from_yaml("{}").unwrap().apply(&master).unwrap(),
        master
    );
}

#[test]
fn rejects_invalid_variants_including_unknown_bullet_targets() {
    for (yaml, expected) in [
        (
            "settings: { max_pages: 0 }",
            "settings.max_pages: must be at least 1",
        ),
        (
            "filter: { tags: [' '] }",
            "filter.tags[0]: must not be blank",
        ),
        (
            "filter: { skill_ids: [' '] }",
            "filter.skill_ids[0]: must not be blank",
        ),
        (
            "experience_bullets: { current: [''] }",
            "experience_bullets.current[0]: must not be blank",
        ),
        ("settings: { pages: 2 }", "unknown field `pages`"),
    ] {
        let error = CvVariant::from_yaml(yaml).unwrap_err().to_string();
        assert!(
            error.contains(expected),
            "{error:?} does not contain {expected:?}"
        );
    }
    let cv = CvDocument::from_yaml(MASTER).unwrap();
    let variant = CvVariant::from_yaml("experience_bullets: { absent: [Synthetic] }").unwrap();
    let error = variant.apply(&cv).unwrap_err().to_string();
    assert_eq!(
        error,
        "experience_bullets.absent: no matching experience id in the master CV"
    );
}

#[test]
fn exports_master_and_variant_schemas_with_strict_shape_and_defaults() {
    let document = serde_json::to_value(CvDocument::json_schema()).unwrap();
    let variant = serde_json::to_value(CvVariant::json_schema()).unwrap();

    assert_eq!(document["title"], "CvDocument");
    assert_eq!(variant["title"], "CvVariant");
    assert_eq!(document["additionalProperties"], false);
    assert_eq!(variant["additionalProperties"], false);
    assert_eq!(
        document["$defs"]["Settings"]["properties"]["max_pages"]["default"],
        1
    );
    assert_eq!(
        document["$defs"]["Settings"]["properties"]["max_pages"]["minimum"],
        1
    );
    assert_eq!(
        document["$defs"]["Font"]["enum"],
        serde_json::json!(["serif", "sans"])
    );
    let date = &document["$defs"]["Date"];
    assert_eq!(date["required"], serde_json::json!(["year"]));
    assert_eq!(date["properties"]["month"]["minimum"], 1);
    assert_eq!(date["properties"]["month"]["maximum"], 12);

    let text_schema = &document["$defs"]["LocalizedText"];
    let choices = text_schema["anyOf"].as_array().unwrap();
    assert!(choices.iter().any(|choice| choice["type"] == "string"));
    let object = choices
        .iter()
        .find(|choice| choice["type"] == "object")
        .unwrap();
    assert_eq!(object["required"], serde_json::json!(["es", "en"]));
    assert_eq!(object["additionalProperties"], false);
    for schema in [&document, &variant] {
        assert_eq!(
            schema["properties"]["skills"]["items"]["$ref"],
            "#/$defs/SkillGroup"
        );
        let group = &schema["$defs"]["SkillGroup"];
        assert_eq!(group["required"], serde_json::json!(["category", "items"]));
        assert_eq!(group["additionalProperties"], false);
        assert_eq!(
            group["properties"]["category"]["$ref"],
            "#/$defs/LocalizedText"
        );
        assert_eq!(
            group["properties"]["items"]["items"]["$ref"],
            "#/$defs/LocalizedText"
        );
    }
    assert_eq!(
        variant["$defs"]["CvFilter"]["properties"]["skill_ids"]["items"]["type"],
        "string"
    );
    for field in [
        "filter",
        "headline",
        "summary",
        "skills",
        "experience_bullets",
        "settings",
    ] {
        assert!(!variant["properties"][field].is_null(), "missing {field}");
    }
}
