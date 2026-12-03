use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dqf_cv::ats::{AtsReport, audit_rendered_cv};
use dqf_cv::domain::{CvDocument, CvVariant, Language};

const FIXTURE: &str = include_str!("fixtures/synthetic-cv.yaml");

struct TestDir(PathBuf);

impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let temp = std::env::temp_dir().canonicalize().unwrap();
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
            .canonicalize()
            .unwrap();
        assert!(
            !temp.starts_with(workspace),
            "use a TMPDIR outside the repo"
        );
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let path = temp.join(format!(
            "dqf-cv-cli-{}-{}-{}",
            std::process::id(),
            timestamp.as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn run(&self, args: &[&str], code: i32) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_dqf-cv"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(code),
            "{args:?}\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn build(&self, input: &str, lang: &str, pdf: &str, options: &[&str], code: i32) -> Output {
        let mut args = vec!["build", "--input", input, "--lang", lang, "--out", pdf];
        args.extend_from_slice(options);
        self.run(&args, code)
    }

    fn overflow_master(&self) {
        let bullets = (0..120)
            .map(|index| format!("      - Completed synthetic milestone {index}.\n"))
            .collect::<String>();
        self.write(
            "overflow.yaml",
            FIXTURE.replace(
                "      - { es: Escribí una biblioteca, en: Wrote a library }\n",
                &bullets,
            ),
        );
    }

    fn write(&self, path: &str, contents: impl AsRef<[u8]>) {
        fs::write(self.0.join(path), contents).unwrap();
    }

    fn read(&self, path: &str) -> Vec<u8> {
        fs::read(self.0.join(path)).unwrap()
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn stdout(output: &Output) -> &str {
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    std::str::from_utf8(&output.stdout).unwrap()
}

fn stderr(output: &Output) -> &str {
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
    std::str::from_utf8(&output.stderr).unwrap()
}

fn report(output: &Output) -> AtsReport {
    serde_json::from_str(stdout(output)).unwrap()
}

#[test]
fn root_and_each_subcommand_have_progressive_help() {
    let dir = TestDir::new();
    let commands: &[(&[&str], &[&str], &str)] = &[
        (
            &[],
            &["setup", "build", "check", "mcp", "skill", "letter"],
            "mcpServers",
        ),
        (&["setup"], &["[DIR]", "--force"], "dqf-cv setup"),
        (
            &["build"],
            &[
                "--input",
                "--variant",
                "--lang",
                "--out",
                "--max-pages",
                "--allow-ats-errors",
                "--json",
            ],
            "--variant variants/example.yaml",
        ),
        (
            &["check"],
            &["<PDF>", "--max-pages", "--show-text", "--json"],
            "dqf-cv check out/cv-en.pdf",
        ),
        (&["mcp"], &[], "mcpServers"),
        (
            &["skill"],
            &["--install", "--force"],
            "dqf-cv skill --install",
        ),
    ];
    for (command, tokens, example) in commands {
        let get_help = |flag| {
            let mut args = command.to_vec();
            args.push(flag);
            dir.run(&args, 0)
        };
        let short = get_help("-h");
        let long = get_help("--help");
        let (short, long) = (stdout(&short), stdout(&long));
        assert!(
            short.contains("Usage:") && short.contains("--help"),
            "{short}"
        );
        for token in *tokens {
            assert!(short.contains(token), "missing {token:?} in {short}");
        }
        for heading in [
            "Workflow:",
            "Examples:",
            "Exit codes:",
            "Harvard ATS rules:",
        ] {
            assert!(!short.contains(heading), "{short}");
            assert!(long.contains(heading), "{long}");
        }
        assert!(long.contains(example), "{long}");
        assert!(long.lines().count() > short.lines().count());
    }
    let mcp = dir.run(&["mcp", "--help"], 0);
    for text in [
        "JSON-RPC",
        "stderr",
        "get_schema",
        "validate_cv",
        "render_cv",
    ] {
        assert!(stdout(&mcp).contains(text));
    }
    assert!(!stdout(&mcp).contains("not yet available"));
    let build = dir.run(&["build", "--help"], 0);
    assert!(stdout(&build).contains("{ year: 2025 }"));
    assert!(stdout(&build).contains("github.com/handle"));
    assert!(fs::read_dir(&dir.0).unwrap().next().is_none());
}

#[test]
fn invalid_arguments_exit_two_without_touching_files() {
    let dir = TestDir::new();
    for (args, expected) in [
        (&["build"][..], "--input"),
        (&["check", "cv.pdf", "--max-pages", "0"][..], "--max-pages"),
        (
            &[
                "build", "--input", "cv.yaml", "--lang", "fr", "--out", "cv.pdf",
            ][..],
            "possible values: es, en",
        ),
    ] {
        let error = dir.run(args, 2);
        assert!(stderr(&error).contains(expected), "{error:?}");
    }
    assert!(fs::read_dir(&dir.0).unwrap().next().is_none());
}

#[test]
fn setup_scaffolds_and_audits_both_languages_and_force_replaces_only_scaffold_files() {
    let dir = TestDir::new();
    assert!(stdout(&dir.run(&["setup", "starter"], 0)).contains("cv.master.yaml"));
    let validate = || {
        let master = String::from_utf8(dir.read("starter/cv.master.yaml")).unwrap();
        let variant = String::from_utf8(dir.read("starter/variants/example.yaml")).unwrap();
        assert!(master.lines().filter(|line| line.starts_with('#')).count() >= 3);
        let master = CvDocument::from_yaml(&master).unwrap();
        CvVariant::from_yaml(&variant)
            .unwrap()
            .apply(&master)
            .unwrap();
        assert!(master.email.ends_with("@example.com"));
        for (path, language, heading) in [
            ("starter/out/cv-en.pdf", Language::En, "Summary"),
            ("starter/out/cv-es.pdf", Language::Es, "Resumen"),
        ] {
            let report = audit_rendered_cv(&dir.read(path), &master, language).unwrap();
            assert!(report.passed, "{:?}", report.issues);
            assert_eq!(report.page_count, 1);
            assert!(report.extracted_text.contains(heading));
        }
    };
    validate();
    dir.write("starter/cv.master.yaml", "edited master");
    dir.write("starter/variants/example.yaml", "edited variant");
    dir.write("starter/out/cv-en.pdf", "edited English PDF");
    dir.write("starter/out/cv-es.pdf", "edited Spanish PDF");
    dir.write("starter/out/keep.txt", "unrelated file");
    assert!(stderr(&dir.run(&["setup", "starter"], 1)).contains("--force"));
    assert_eq!(dir.read("starter/cv.master.yaml"), b"edited master");
    assert_eq!(dir.read("starter/variants/example.yaml"), b"edited variant");
    assert_eq!(dir.read("starter/out/cv-en.pdf"), b"edited English PDF");
    assert_eq!(dir.read("starter/out/cv-es.pdf"), b"edited Spanish PDF");
    assert!(stdout(&dir.run(&["setup", "starter", "--force"], 0)).contains("cv.master.yaml"));
    validate();
    assert_eq!(dir.read("starter/out/keep.txt"), b"unrelated file");
}

#[test]
fn setup_defaults_to_current_directory_and_preflights_even_a_late_collision() {
    let dir = TestDir::new();
    fs::create_dir(dir.0.join("out")).unwrap();
    dir.write("out/cv-en.pdf", "existing PDF");
    assert!(stderr(&dir.run(&["setup"], 1)).contains("out/cv-en.pdf"));
    assert_eq!(dir.read("out/cv-en.pdf"), b"existing PDF");
    for missing in ["cv.master.yaml", "variants", "out/cv-es.pdf"] {
        assert!(!dir.0.join(missing).exists(), "unexpected {missing}");
    }
    assert!(stdout(&dir.run(&["setup", "--force"], 0)).contains("cv.master.yaml"));
    assert!(dir.0.join("out/cv-es.pdf").is_file());
}

#[test]
fn build_renders_english_and_spanish_and_keeps_inputs_unchanged() {
    let dir = TestDir::new();
    let variant =
        "headline: { es: Líder de plataforma, en: Platform Lead }\nfilter: { ids: [current] }\n";
    dir.write("master.yaml", FIXTURE);
    dir.write("variant.yaml", variant);
    let en = dir.build("master.yaml", "en", "nested/out/cv-en.pdf", &[], 0);
    assert!(stdout(&en).contains("ATS PASS"));
    let master = CvDocument::from_yaml(FIXTURE).unwrap();
    let en_report =
        audit_rendered_cv(&dir.read("nested/out/cv-en.pdf"), &master, Language::En).unwrap();
    assert!(en_report.passed);
    assert!(en_report.extracted_text.contains("Software Engineer"));
    assert!(en_report.extracted_text.contains("Example Works"));
    let es = dir.build(
        "master.yaml",
        "es",
        "nested/out/cv-es.pdf",
        &["--variant", "variant.yaml", "--json"],
        0,
    );
    let es_report = report(&es);
    let resolved = CvVariant::from_yaml(variant)
        .unwrap()
        .apply(&master)
        .unwrap();
    assert_eq!(
        es_report,
        audit_rendered_cv(&dir.read("nested/out/cv-es.pdf"), &resolved, Language::Es).unwrap()
    );
    assert!(es_report.passed);
    assert!(es_report.extracted_text.contains("Líder de plataforma"));
    assert!(!es_report.extracted_text.contains("Example Works"));
    assert_eq!(dir.read("master.yaml"), FIXTURE.as_bytes());
    assert_eq!(dir.read("variant.yaml"), variant.as_bytes());
}

#[test]
fn build_does_not_overwrite_a_yaml_input_as_output() {
    let dir = TestDir::new();
    dir.write("master.yaml", FIXTURE);
    dir.write("variant.yaml", "{}");
    fs::hard_link(dir.0.join("master.yaml"), dir.0.join("alias.pdf")).unwrap();
    for path in ["master.yaml", "alias.pdf", "variant.yaml"] {
        let result = dir.build("master.yaml", "en", path, &["--variant", "variant.yaml"], 1);
        assert!(stderr(&result).contains("input"), "{result:?}");
    }
    assert_eq!(dir.read("master.yaml"), FIXTURE.as_bytes());
    assert_eq!(dir.read("alias.pdf"), FIXTURE.as_bytes());
    assert_eq!(dir.read("variant.yaml"), b"{}");
}

#[test]
fn build_reports_validation_errors_before_writing() {
    let dir = TestDir::new();
    dir.write("invalid.yaml", "unknown: true");
    dir.write("master.yaml", FIXTURE);
    dir.write(
        "invalid-variant.yaml",
        "experience_bullets: { unknown: [No match] }",
    );
    let master = dir.build("invalid.yaml", "en", "out/master.pdf", &[], 1);
    assert!(stderr(&master).contains("invalid.yaml"));
    let variant = dir.build(
        "master.yaml",
        "en",
        "out/variant.pdf",
        &["--variant", "invalid-variant.yaml"],
        1,
    );
    assert!(stderr(&variant).contains("invalid-variant.yaml"));
    assert!(!dir.0.join("out").exists());
    assert_eq!(dir.read("master.yaml"), FIXTURE.as_bytes());
}

#[test]
fn build_preserves_overflow_pdf_and_handles_both_page_limit_controls() {
    let dir = TestDir::new();
    dir.overflow_master();
    let initial = dir.read("overflow.yaml");
    let strict = dir.build("overflow.yaml", "en", "strict.pdf", &["--json"], 1);
    let strict = report(&strict);
    assert!(!strict.passed && strict.page_count > 1 && strict.max_pages == 1);
    assert!(
        strict
            .issues
            .iter()
            .any(|issue| issue.code == "PAGE_LIMIT_EXCEEDED")
    );
    assert!(dir.read("strict.pdf").starts_with(b"%PDF"));
    let allowed = dir.build(
        "overflow.yaml",
        "en",
        "allowed.pdf",
        &["--json", "--allow-ats-errors"],
        0,
    );
    assert_eq!(report(&allowed), strict);
    assert!(dir.read("allowed.pdf").starts_with(b"%PDF"));

    let limit = strict.page_count.to_string();
    let adjusted = dir.build(
        "overflow.yaml",
        "en",
        "adjusted.pdf",
        &["--json", "--max-pages", &limit],
        0,
    );
    let adjusted = report(&adjusted);
    assert!(adjusted.passed);
    assert_eq!(adjusted.max_pages as usize, strict.page_count);
    assert!(dir.read("adjusted.pdf").starts_with(b"%PDF"));
    assert_eq!(dir.read("overflow.yaml"), initial);
}

#[test]
fn check_reports_pass_fail_extracted_text_and_json() {
    let dir = TestDir::new();
    dir.write("master.yaml", FIXTURE);
    dir.overflow_master();
    dir.build("master.yaml", "en", "pass.pdf", &[], 0);
    dir.build(
        "overflow.yaml",
        "en",
        "fail.pdf",
        &["--allow-ats-errors"],
        0,
    );
    let pass_pdf = dir.read("pass.pdf");
    let fail_pdf = dir.read("fail.pdf");
    let pass = dir.run(&["check", "pass.pdf"], 0);
    assert!(stdout(&pass).contains("ATS PASS"));
    assert!(!stdout(&pass).contains("Alex Example"));
    let text = dir.run(&["check", "pass.pdf", "--show-text"], 0);
    assert!(stdout(&text).contains("Alex Example"));
    let pass = report(&dir.run(&["check", "pass.pdf", "--json"], 0));
    assert!(pass.passed && pass.extracted_text.contains("Alex Example"));

    let fail = dir.run(&["check", "fail.pdf"], 1);
    assert!(stdout(&fail).contains("ATS FAIL"));
    assert!(stdout(&fail).contains("PAGE_LIMIT_EXCEEDED"));
    let fail = report(&dir.run(&["check", "fail.pdf", "--json"], 1));
    assert!(!fail.passed && fail.page_count > 1);
    let limit = fail.page_count.to_string();
    let relaxed = report(&dir.run(&["check", "fail.pdf", "--max-pages", &limit, "--json"], 0));
    assert!(relaxed.passed);
    assert_eq!(dir.read("pass.pdf"), pass_pdf);
    assert_eq!(dir.read("fail.pdf"), fail_pdf);
}

#[test]
fn skill_force_requires_install() {
    let dir = TestDir::new();
    assert!(stderr(&dir.run(&["skill", "--force"], 2)).contains("--install"));
    assert!(fs::read_dir(&dir.0).unwrap().next().is_none());
}

const LETTER_FIXTURE: &str = include_str!("fixtures/synthetic-letter.yaml");

fn build_letter(
    dir: &TestDir,
    input: &str,
    lang: &str,
    pdf: &str,
    options: &[&str],
    code: i32,
) -> Output {
    let mut args = vec![
        "letter", "build", "--input", input, "--lang", lang, "--out", pdf,
    ];
    args.extend_from_slice(options);
    dir.run(&args, code)
}

#[test]
fn letter_init_creates_a_buildable_starter_and_preserves_edits() {
    let dir = TestDir::new();
    dir.run(&["letter", "init"], 0);
    assert!(dir.0.join("letter.yaml").is_file());
    build_letter(&dir, "letter.yaml", "en", "out/starter.pdf", &[], 0);
    assert!(dir.read("out/starter.pdf").starts_with(b"%PDF"));

    dir.run(&["letter", "init", "custom.yaml"], 0);
    assert!(dir.0.join("custom.yaml").is_file());
    dir.write("custom.yaml", LETTER_FIXTURE);
    dir.run(&["letter", "init", "custom.yaml"], 1);
    assert_eq!(dir.read("custom.yaml"), LETTER_FIXTURE.as_bytes());
}

#[test]
fn letter_build_preserves_complete_selectable_text_in_both_languages() {
    use dqf_cv::ats::audit_pdf_bytes;

    let dir = TestDir::new();
    dir.write("letter.yaml", LETTER_FIXTURE);

    for (lang, date, recipient, subject, salutation, first, second, closing, untranslated) in [
        (
            "en",
            "December 3, 2026",
            "Talent Acquisition Main Office",
            "Engineering application",
            "Dear hiring team,",
            "I designed a search application for a library. The application keeps a search history and lets readers browse the catalog on a slow connection.",
            "I also documented the process and taught the team how to maintain the application.",
            "Sincerely,",
            "Postulación a ingeniería",
        ),
        (
            "es",
            "3 de diciembre de 2026",
            "Selección de personal Oficina Central",
            "Postulación a ingeniería",
            "Estimado equipo de selección:",
            "Diseñé una aplicación de búsqueda para una biblioteca. La solución permite consultar el catálogo con conexión limitada y conserva el historial de búsqueda.",
            "También documenté el proceso y enseñé a mantener la aplicación.",
            "Atentamente,",
            "Engineering application",
        ),
    ] {
        let pdf_path = format!("out/letter-{lang}.pdf");
        let output = build_letter(&dir, "letter.yaml", lang, &pdf_path, &["--json"], 0);
        let reported = report(&output);
        let pdf = dir.read(&pdf_path);
        let extracted = audit_pdf_bytes(&pdf, 1, &[], &[]).unwrap();

        assert!(reported.passed, "{:?}", reported.issues);
        assert_eq!(reported.page_count, 1);
        assert_eq!(reported.max_pages, 1);
        assert_eq!(reported.extracted_text, extracted.extracted_text);
        let text = extracted
            .extracted_text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let mut remaining = text.as_str();
        for expected in [
            "Alex Ejemplo",
            date,
            recipient,
            subject,
            salutation,
            first,
            second,
            "Example Labs",
            closing,
            "Alex Ejemplo",
        ] {
            let (_, rest) = remaining
                .split_once(expected)
                .unwrap_or_else(|| panic!("Missing {expected:?} in reading order: {text}"));
            remaining = rest;
        }
        assert!(!text.contains(untranslated), "{text}");
        for contact in ["Ciudad Ejemplo", "alex@example.com", "+1 202-555-0142"] {
            assert!(text.contains(contact), "Missing {contact:?}: {text}");
        }
        for url in ["mailto:alex@example.com", "https://example.com/work"] {
            assert!(extracted.links.iter().any(|link| link == url), "{url}");
        }
    }

    assert_eq!(dir.read("letter.yaml"), LETTER_FIXTURE.as_bytes());
}

#[test]
fn letter_build_audits_page_count_before_replacing_the_output() {
    let dir = TestDir::new();
    let paragraphs = (1..=72)
        .map(|index| format!("  - Synthetic paragraph number {index}.\n"))
        .collect::<String>();
    let letter = format!(
        "name: Alex Example\nsubject: Example application\nsalutation: Dear team\nclosing: Sincerely\nparagraphs:\n{paragraphs}"
    );
    dir.write("letter.yaml", &letter);
    dir.write("letter.pdf", "previous file");

    let strict = build_letter(&dir, "letter.yaml", "en", "letter.pdf", &["--json"], 1);
    let strict = report(&strict);
    assert!(!strict.passed);
    assert_eq!(strict.max_pages, 1);
    assert!(
        strict
            .issues
            .iter()
            .any(|issue| issue.code == "PAGE_LIMIT_EXCEEDED")
    );
    assert_eq!(dir.read("letter.pdf"), b"previous file");

    let output = build_letter(
        &dir,
        "letter.yaml",
        "en",
        "letter.pdf",
        &["--max-pages", "10", "--json"],
        0,
    );
    let audit = report(&output);
    assert!(audit.passed, "{:?}", audit.issues);
    assert!((2..=10).contains(&audit.page_count));
    assert_eq!(strict.page_count, audit.page_count);
    assert_eq!(audit.max_pages, 10);
    assert!(
        audit
            .extracted_text
            .contains("Synthetic paragraph number 72.")
    );
    assert!(dir.read("letter.pdf").starts_with(b"%PDF"));
    assert_eq!(dir.read("letter.yaml"), letter.as_bytes());
}

#[test]
fn letter_build_rejects_invalid_yaml_and_output_aliases() {
    let dir = TestDir::new();
    dir.write("letter.yaml", LETTER_FIXTURE);
    fs::hard_link(dir.0.join("letter.yaml"), dir.0.join("alias.pdf")).unwrap();
    for output in ["letter.yaml", "alias.pdf"] {
        build_letter(&dir, "letter.yaml", "en", output, &[], 1);
        assert_eq!(dir.read(output), LETTER_FIXTURE.as_bytes());
    }
    assert_eq!(dir.read("letter.yaml"), LETTER_FIXTURE.as_bytes());

    for invalid in [
        "name: [",
        "name: Alex Example\nsubject: Application\nsalutation: Dear team\nparagraphs: []\nclosing: Sincerely\n",
        "name: Alex Example\nsubject: Application\nsalutation: Dear team\nparagraphs: [Example paragraph]\n",
    ] {
        dir.write("invalid.yaml", invalid);
        build_letter(&dir, "invalid.yaml", "en", "out/invalid.pdf", &[], 1);
        assert!(!dir.0.join("out/invalid.pdf").exists());
        assert_eq!(dir.read("invalid.yaml"), invalid.as_bytes());
    }
}
