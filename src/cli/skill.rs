use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;

use super::{at_path, create_parent};

pub(super) const MARKDOWN: &str = include_str!("../../skills/dqf-cv/SKILL.md");
const FILES: [(&str, &str); 4] = [
    ("SKILL.md", MARKDOWN),
    (
        "assets/cv.master.yaml",
        include_str!("../../skills/dqf-cv/assets/cv.master.yaml"),
    ),
    (
        "assets/example-variant.yaml",
        include_str!("../../skills/dqf-cv/assets/example-variant.yaml"),
    ),
    (
        "references/harvard-ats-and-mcp.md",
        include_str!("../../skills/dqf-cv/references/harvard-ats-and-mcp.md"),
    ),
];

pub(super) fn install(root: &Path, force: bool) -> Result<(), String> {
    for path in [
        root.to_path_buf(),
        root.join("assets"),
        root.join("references"),
    ] {
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(at_path(&path, "expected a skill directory")),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(at_path(&path, error)),
        }
    }

    let mut existing = [false; FILES.len()];
    for (found, (name, _)) in existing.iter_mut().zip(FILES) {
        let path = root.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(at_path(&path, "expected a regular skill file"));
            }
            Ok(_) if !force => {
                return Err(at_path(
                    &path,
                    "already exists; use --force to replace skill files",
                ));
            }
            Ok(_) => *found = true,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(at_path(&path, error)),
        }
    }

    for ((name, contents), replace) in FILES.into_iter().zip(existing) {
        let path = root.join(name);
        create_parent(&path)?;
        if replace {
            // Replace the directory entry instead of truncating any hard-linked file.
            fs::remove_file(&path).map_err(|error| at_path(&path, error))?;
        }
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .and_then(|mut file| file.write_all(contents.as_bytes()))
            .map_err(|error| at_path(&path, error))?;
    }
    Ok(())
}
