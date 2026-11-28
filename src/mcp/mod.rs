//! MCP tools for the bilingual CV workflow, served over JSON-RPC stdio.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, Implementation, ServerCapabilities, ServerConfig};
use rmcp::service::QuitReason;
use rmcp::{ServerHandler, ServiceExt, tool, tool_handler, tool_router};
use same_file::Handle;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ats::audit_rendered_cv;
use crate::domain::{CvDocument, CvVariant, DomainError, Language};
use crate::render::render_pdf;

/// Serve until the MCP client closes the connection. Stdout belongs to the transport.
#[tokio::main(flavor = "current_thread")]
pub async fn serve_stdio() -> Result<(), String> {
    let service = CvServer
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|error| format!("MCP initialization failed: {error}"))?;
    match service.waiting().await {
        Ok(QuitReason::JoinError(error)) | Err(error) => Err(format!("MCP task failed: {error}")),
        Ok(_) => Ok(()),
    }
}

struct CvServer;

#[tool_handler]
impl ServerHandler for CvServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                env!("CARGO_PKG_NAME"),
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions("Use get_schema to discover the CV formats and Harvard ATS rules.")
    }
}

#[tool_router]
impl CvServer {
    #[tool(description = "Return the CV and variant JSON Schemas plus Harvard ATS rules.")]
    fn get_schema(&self) -> CallToolResult {
        CallToolResult::structured(json!({
            "cv_document": CvDocument::json_schema(),
            "cv_variant": CvVariant::json_schema(),
            "ats_rules": [
                "Use a single US Letter column, standard section headings, and selectable text.",
                "Keep contact details in the body and use clickable links.",
                "Avoid icons, graphics, and tables. Aim for one page and check reading order.",
            ],
        }))
    }

    #[tool(
        description = "Validate exactly one of master_path, cv, or cv_yaml without writing files."
    )]
    fn validate_cv(&self, Parameters(request): Parameters<CvSource>) -> CallToolResult {
        let errors: Vec<String> = request.resolve().err().into_iter().collect();
        CallToolResult::structured(json!({"valid": errors.is_empty(), "errors": errors}))
    }

    #[tool(
        description = "Render a Harvard CV PDF from exactly one of master_path, cv, or cv_yaml, and return its ATS audit."
    )]
    fn render_cv(&self, Parameters(request): Parameters<RenderRequest>) -> CallToolResult {
        match request.render() {
            Ok(report) => CallToolResult::structured(report),
            Err(error) => CallToolResult::structured_error(json!({"error": error})),
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct CvSource {
    /// Bilingual master YAML path, relative to the server's working directory or absolute.
    master_path: Option<PathBuf>,
    /// Optional variant YAML path. Requires master_path.
    variant_path: Option<PathBuf>,
    /// Full inline CV object, instead of master_path or cv_yaml.
    #[schemars(with = "Option<CvDocument>")]
    cv: Option<Value>,
    /// Full inline CV YAML string, instead of master_path or cv.
    cv_yaml: Option<String>,
    /// Optional inline variant applied after any variant_path.
    #[schemars(with = "Option<CvVariant>")]
    overrides: Option<Value>,
}

struct ResolvedCv {
    doc: CvDocument,
    inputs: Vec<Handle>,
}

impl CvSource {
    fn resolve(self) -> Result<ResolvedCv, String> {
        let mut inputs = Vec::new();
        let mut doc = match (&self.master_path, self.cv, self.cv_yaml) {
            (Some(path), None, None) => read_yaml(path, CvDocument::from_yaml, &mut inputs)?,
            (None, Some(value), None) => inline_document(value)?,
            (None, None, Some(yaml)) => {
                CvDocument::from_yaml(&yaml).map_err(|error| format!("cv_yaml: {error}"))?
            }
            _ => return Err("provide exactly one of master_path, cv, or cv_yaml".into()),
        };
        if let Some(path) = self.variant_path {
            if self.master_path.is_none() {
                return Err("variant_path requires master_path".into());
            }
            let variant = read_yaml(&path, CvVariant::from_yaml, &mut inputs)?;
            doc = variant.apply(&doc).map_err(|error| at_path(&path, error))?;
        }
        if let Some(value) = self.overrides {
            let variant: CvVariant =
                serde_json::from_value(value).map_err(|error| format!("overrides: {error}"))?;
            doc = variant
                .apply(&doc)
                .map_err(|error| format!("overrides: {error}"))?;
        }
        Ok(ResolvedCv { doc, inputs })
    }
}

fn inline_document(value: Value) -> Result<CvDocument, String> {
    let document: CvDocument =
        serde_json::from_value(value).map_err(|error| format!("cv: {error}"))?;
    document
        .validate()
        .map_err(|error| format!("cv: {error}"))?;
    Ok(document)
}

#[derive(Deserialize, JsonSchema)]
struct RenderRequest {
    #[serde(flatten)]
    source: CvSource,
    /// Output language: es or en.
    lang: Language,
    /// PDF destination. Parent directories are created as needed.
    out_path: PathBuf,
    /// Override the resolved document's ATS page limit.
    #[schemars(range(min = 1))]
    max_pages: Option<u32>,
}

impl RenderRequest {
    fn render(self) -> Result<Value, String> {
        let ResolvedCv { mut doc, inputs } = self.source.resolve()?;
        if let Some(max_pages) = self.max_pages {
            if max_pages == 0 {
                return Err("max_pages must be at least 1".into());
            }
            doc.settings.max_pages = max_pages;
        }
        let pdf = render_pdf(&doc, self.lang).map_err(|error| error.to_string())?;
        write_pdf(&self.out_path, &inputs, &pdf.bytes)?;
        let ats_report = audit_rendered_cv(&pdf.bytes, &doc, self.lang)
            .map_err(|error| at_path(&self.out_path, error))?;
        Ok(json!({
            "pdf_path": self.out_path,
            "language": self.lang,
            "pages": ats_report.page_count,
            "ats_report": ats_report,
        }))
    }
}

fn read_yaml<T>(
    path: &Path,
    parse: impl FnOnce(&str) -> Result<T, DomainError>,
    inputs: &mut Vec<Handle>,
) -> Result<T, String> {
    let mut input = File::open(path)
        .and_then(Handle::from_file)
        .map_err(|error| at_path(path, error))?;
    let mut yaml = String::new();
    input
        .as_file_mut()
        .read_to_string(&mut yaml)
        .map_err(|error| at_path(path, error))?;
    let document = parse(&yaml).map_err(|error| at_path(path, error))?;
    inputs.push(input);
    Ok(document)
}

fn write_pdf(path: &Path, inputs: &[Handle], bytes: &[u8]) -> Result<(), String> {
    // Never truncate on open: compare the actual write handle to the exact inputs read.
    let stdout = Handle::stdout().map_err(|error| format!("could not identify stdout: {error}"))?;
    let mut options = OpenOptions::new();
    options.write(true);
    match fs::metadata(path) {
        Ok(metadata) if !metadata.is_file() => {
            return Err(at_path(path, "output must be a regular file"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = path
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                fs::create_dir_all(parent).map_err(|error| at_path(parent, error))?;
            }
            options.create_new(true);
        }
        Err(error) => return Err(at_path(path, error)),
    };
    let mut output = options
        .open(path)
        .and_then(Handle::from_file)
        .map_err(|error| at_path(path, error))?;
    if inputs.contains(&output) {
        return Err(at_path(path, "output must not overwrite a YAML input"));
    }
    if output == stdout {
        return Err(at_path(
            path,
            "output must not overwrite the MCP stdout stream",
        ));
    }
    let output = output.as_file_mut();
    if !output
        .metadata()
        .map_err(|error| at_path(path, error))?
        .is_file()
    {
        return Err(at_path(path, "output must be a regular file"));
    }
    output
        .set_len(0)
        .and_then(|()| output.write_all(bytes))
        .map_err(|error| at_path(path, error))
}

fn at_path(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}
