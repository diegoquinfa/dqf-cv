use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dqf_cv::domain::{CvDocument, CvVariant};
use serde::Deserialize;

const FILES: [&str; 4] = [
    "SKILL.md",
    "assets/cv.master.yaml",
    "assets/example-variant.yaml",
    "references/harvard-ats-and-mcp.md",
];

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
            "dqf-cv-skill-{}-{}-{}",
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
            .args(["skill"])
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
}

impl Drop for TestDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn skill_source(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("skills/dqf-cv")
            .join(name),
    )
    .unwrap()
}

fn assert_installed(root: &Path) {
    for name in FILES {
        assert_eq!(fs::read(root.join(name)).unwrap(), skill_source(name));
    }
}

#[derive(Deserialize)]
struct Frontmatter {
    name: String,
    description: String,
    license: String,
    metadata: Metadata,
}

#[derive(Deserialize)]
struct Metadata {
    author: String,
    version: String,
}

#[test]
fn skill_prints_exact_markdown_without_writing_files() {
    let dir = TestDir::new();
    let output = dir.run(&[], 0);
    assert!(output.stderr.is_empty());
    assert_eq!(output.stdout, skill_source("SKILL.md"));
    assert!(fs::read_dir(dir.0.as_path()).unwrap().next().is_none());
}

#[test]
fn printed_skill_has_valid_frontmatter_ordered_sections_and_local_links() {
    let output = TestDir::new().run(&[], 0);
    let markdown = std::str::from_utf8(&output.stdout).unwrap();
    let (yaml, body) = markdown
        .strip_prefix("---\n")
        .unwrap()
        .split_once("\n---\n")
        .unwrap();
    let header: Frontmatter = serde_saphyr::from_str(yaml).unwrap();
    assert_eq!(header.name, "dqf-cv");
    assert_eq!(header.license, "Apache-2.0");
    assert_eq!(header.metadata.author, "diegoquinfa");
    assert_eq!(header.metadata.version, "1.0");
    assert!(header.description.starts_with("Trigger:"));
    assert!(header.description.chars().count() <= 160);
    let description = yaml
        .lines()
        .find_map(|line| line.strip_prefix("description: "))
        .unwrap();
    assert!(description.starts_with('"') && description.ends_with('"'));
    assert_eq!(
        body.lines()
            .filter_map(|line| line.strip_prefix("## "))
            .collect::<Vec<_>>(),
        [
            "Activation Contract",
            "Hard Rules",
            "Decision Gates",
            "Execution Steps",
            "Output Contract",
            "References"
        ]
    );
    let mut links: Vec<_> = body
        .split("](")
        .skip(1)
        .map(|link| link.split_once(')').unwrap().0)
        .collect();
    links.sort_unstable();
    assert_eq!(links, FILES[1..]);
}

#[test]
fn install_writes_all_embedded_files_and_the_example_variant_applies() {
    let dir = TestDir::new();
    let output = dir.run(&["--install", "new/skills"], 0);
    assert!(output.stderr.is_empty());
    let root = dir.0.join("new/skills/dqf-cv");
    assert_installed(&root);
    let master = CvDocument::from_yaml(&fs::read_to_string(root.join(FILES[1])).unwrap()).unwrap();
    CvVariant::from_yaml(&fs::read_to_string(root.join(FILES[2])).unwrap())
        .unwrap()
        .apply(&master)
        .unwrap();
}

#[test]
fn install_preflights_every_target_and_force_replaces_only_bundle_files() {
    let dir = TestDir::new();
    let root = dir.0.join("skills/dqf-cv");
    fs::create_dir_all(root.join("references")).unwrap();
    fs::write(root.join(FILES[3]), "edited reference").unwrap();
    fs::write(root.join("notes.txt"), "keep").unwrap();
    let refused = dir.run(&["--install", "skills"], 1);
    let error = String::from_utf8(refused.stderr).unwrap();
    assert!(error.contains(FILES[3]) && error.contains("--force"));
    assert!(refused.stdout.is_empty());
    assert!(!root.join("SKILL.md").exists());
    assert!(!root.join("assets").exists());
    assert_eq!(fs::read(root.join(FILES[3])).unwrap(), b"edited reference");

    let forced = dir.run(&["--install", "skills", "--force"], 0);
    assert!(forced.stderr.is_empty());
    assert_installed(&root);
    assert_eq!(fs::read(root.join("notes.txt")).unwrap(), b"keep");
}
