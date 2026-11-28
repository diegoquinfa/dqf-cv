use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;

use crate::ats::audit_rendered_cv;
use crate::domain::{CvDocument, CvVariant, Language};
use crate::render::render_pdf;

use super::{at_path, create_parent};

const MASTER: &str = include_str!("../../templates/cv.master.yaml");
const VARIANT: &str = include_str!("../../templates/example-variant.yaml");
const MASTER_PATH: &str = "cv.master.yaml";
const VARIANT_PATH: &str = "variants/example.yaml";
const ES_PATH: &str = "out/cv-es.pdf";
const EN_PATH: &str = "out/cv-en.pdf";

pub(super) fn scaffold(dir: &Path, force: bool) -> Result<(), String> {
    for name in ["variants", "out"] {
        let path = dir.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(at_path(&path, "expected an output directory")),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(at_path(&path, error)),
        }
    }
    for name in [MASTER_PATH, VARIANT_PATH, ES_PATH, EN_PATH] {
        let path = dir.join(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(at_path(&path, "expected a regular starter file"));
            }
            Ok(_) if !force => {
                return Err(at_path(
                    &path,
                    "already exists; use --force to replace starter files",
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(at_path(&path, error)),
        }
    }

    let master =
        CvDocument::from_yaml(MASTER).map_err(|error| at_path(Path::new(MASTER_PATH), error))?;
    CvVariant::from_yaml(VARIANT)
        .and_then(|variant| variant.apply(&master))
        .map_err(|error| at_path(Path::new(VARIANT_PATH), error))?;
    let es = render_starter(&master, Language::Es, ES_PATH)?;
    let en = render_starter(&master, Language::En, EN_PATH)?;
    for (name, bytes) in [
        (MASTER_PATH, MASTER.as_bytes()),
        (VARIANT_PATH, VARIANT.as_bytes()),
        (ES_PATH, &es),
        (EN_PATH, &en),
    ] {
        let path = dir.join(name);
        create_parent(&path)?;
        OpenOptions::new()
            .write(true)
            .create_new(!force)
            .create(force)
            .truncate(force)
            .open(&path)
            .and_then(|mut file| file.write_all(bytes))
            .map_err(|error| at_path(&path, error))?;
    }
    Ok(())
}

fn render_starter(master: &CvDocument, language: Language, name: &str) -> Result<Vec<u8>, String> {
    let path = Path::new(name);
    let pdf = render_pdf(master, language).map_err(|error| at_path(path, error))?;
    let report =
        audit_rendered_cv(&pdf.bytes, master, language).map_err(|error| at_path(path, error))?;
    if !report.passed {
        return Err(at_path(
            path,
            format!("starter ATS audit failed: {:?}", report.issues),
        ));
    }
    Ok(pdf.bytes)
}
