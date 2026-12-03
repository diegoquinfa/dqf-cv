//! Command-line entry points for bilingual CVs and cover letters.

mod help;
mod letter;
mod setup;
mod skill;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum, value_parser};

use crate::ats::{AtsReport, audit_pdf_file, audit_rendered_cv};
use crate::domain::{CvDocument, CvVariant, Language};
use crate::render::render_pdf;

#[derive(Parser)]
#[command(
    name = "dqf-cv",
    version,
    about = "Build and audit bilingual Harvard-style CVs and cover letters.",
    after_long_help = help::ROOT
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Create a starter CV workspace.", after_long_help = help::SETUP)]
    Setup {
        #[arg(value_name = "DIR", default_value = ".")]
        dir: PathBuf,
        #[arg(long, help = "Replace existing starter files")]
        force: bool,
    },
    #[command(about = "Render and audit a CV from YAML.", after_long_help = help::BUILD)]
    Build(BuildArgs),
    #[command(about = "Create or build a cover letter.", after_long_help = help::LETTER)]
    Letter {
        #[command(subcommand)]
        command: letter::LetterCommand,
    },
    #[command(about = "Audit an existing PDF.", after_long_help = help::CHECK)]
    Check {
        #[arg(value_name = "PDF")]
        pdf: PathBuf,
        #[arg(long, value_name = "N", default_value_t = 1, value_parser = value_parser!(u32).range(1..), help = "Maximum PDF pages")]
        max_pages: u32,
        #[arg(long, help = "Include extracted text in the human report")]
        show_text: bool,
        #[arg(long, help = "Print the audit as JSON")]
        json: bool,
    },
    #[command(about = "Run the MCP stdio server.", after_long_help = help::MCP)]
    Mcp,
    #[command(about = "Print or install the agent skill.", after_long_help = help::SKILL)]
    Skill {
        #[arg(long, value_name = "DIR", help = "Install the skill into a directory")]
        install: Option<PathBuf>,
        #[arg(
            long,
            requires = "install",
            help = "Replace existing installed skill files"
        )]
        force: bool,
    },
}

#[derive(Args)]
struct BuildArgs {
    #[arg(long, value_name = "MASTER", help = "Bilingual master YAML")]
    input: PathBuf,
    #[arg(long, value_name = "VARIANT", help = "Optional YAML overlay")]
    variant: Option<PathBuf>,
    #[arg(long, value_enum, help = "PDF language")]
    lang: OutputLanguage,
    #[arg(long, value_name = "PDF", help = "Output PDF path")]
    out: PathBuf,
    #[arg(long, value_name = "N", value_parser = value_parser!(u32).range(1..), help = "Override the CV's page limit")]
    max_pages: Option<u32>,
    #[arg(long, help = "Return success even if the ATS audit fails")]
    allow_ats_errors: bool,
    #[arg(long, help = "Print the audit as JSON")]
    json: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum OutputLanguage {
    Es,
    En,
}

impl From<OutputLanguage> for Language {
    fn from(language: OutputLanguage) -> Self {
        match language {
            OutputLanguage::Es => Self::Es,
            OutputLanguage::En => Self::En,
        }
    }
}

/// Parse process arguments, execute a command, and return its exit status.
pub fn run() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let code = u8::try_from(error.exit_code()).unwrap_or(1);
            return if error.print().is_ok() {
                ExitCode::from(code)
            } else {
                ExitCode::FAILURE
            };
        }
    };
    match execute(cli.command) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn execute(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Setup { dir, force } => {
            setup::scaffold(&dir, force)?;
            writeln!(
                io::stdout().lock(),
                "Created {}",
                dir.join("cv.master.yaml").display()
            )
            .map_err(output_error)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Build(args) => build(args),
        Command::Letter { command } => letter::execute(command),
        Command::Check {
            pdf,
            max_pages,
            show_text,
            json,
        } => {
            let report = audit_pdf_file(&pdf, max_pages).map_err(|error| at_path(&pdf, error))?;
            print_report(&pdf, &report, json, show_text)?;
            Ok(audit_exit(report.passed))
        }
        Command::Mcp => crate::mcp::serve_stdio().map(|()| ExitCode::SUCCESS),
        Command::Skill { install, force } => run_skill(install, force),
    }
}

fn run_skill(install: Option<PathBuf>, force: bool) -> Result<ExitCode, String> {
    let mut out = io::stdout().lock();
    if let Some(dir) = install {
        let root = dir.join("dqf-cv");
        skill::install(&root, force)?;
        writeln!(out, "Installed {}", root.display()).map_err(output_error)?;
    } else {
        out.write_all(skill::MARKDOWN.as_bytes())
            .map_err(output_error)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn build(args: BuildArgs) -> Result<ExitCode, String> {
    let yaml = fs::read_to_string(&args.input).map_err(|error| at_path(&args.input, error))?;
    let mut doc = CvDocument::from_yaml(&yaml).map_err(|error| at_path(&args.input, error))?;
    if let Some(path) = &args.variant {
        let yaml = fs::read_to_string(path).map_err(|error| at_path(path, error))?;
        doc = CvVariant::from_yaml(&yaml)
            .and_then(|variant| variant.apply(&doc))
            .map_err(|error| at_path(path, error))?;
    }
    if let Some(max_pages) = args.max_pages {
        doc.settings.max_pages = max_pages;
    }

    protect_inputs(
        &args.out,
        std::iter::once(args.input.as_path()).chain(args.variant.as_deref()),
    )?;
    let language = args.lang.into();
    let pdf = render_pdf(&doc, language).map_err(|error| error.to_string())?;
    create_parent(&args.out)?;
    fs::write(&args.out, &pdf.bytes).map_err(|error| at_path(&args.out, error))?;

    let report =
        audit_rendered_cv(&pdf.bytes, &doc, language).map_err(|error| at_path(&args.out, error))?;
    print_report(&args.out, &report, args.json, false)?;
    Ok(audit_exit(report.passed || args.allow_ats_errors))
}

fn protect_inputs<'a>(
    out: &Path,
    inputs: impl IntoIterator<Item = &'a Path>,
) -> Result<(), String> {
    match fs::metadata(out) {
        Ok(metadata) if !metadata.is_file() => {
            return Err(at_path(out, "output must be a regular file"));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(at_path(out, error)),
    }
    // Compare file identity, not just paths: symlinks and hard links can alias inputs.
    for input in inputs {
        if same_file::is_same_file(input, out).map_err(|error| at_path(out, error))? {
            return Err(at_path(out, "output must not overwrite a YAML input"));
        }
    }
    Ok(())
}

fn audit_exit(success: bool) -> ExitCode {
    if success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_report(
    path: &Path,
    report: &AtsReport,
    json: bool,
    show_text: bool,
) -> Result<(), String> {
    let mut out = io::stdout().lock();
    if json {
        let json = serde_json::to_string_pretty(report).map_err(|error| error.to_string())?;
        return writeln!(out, "{json}").map_err(output_error);
    }
    let status = if report.passed { "PASS" } else { "FAIL" };
    writeln!(
        out,
        "ATS {status}: {} ({} pages, limit {}; {} extracted characters)",
        path.display(),
        report.page_count,
        report.max_pages,
        report.character_count,
    )
    .map_err(output_error)?;
    for issue in &report.issues {
        writeln!(
            out,
            "{:?} [{}]: {}",
            issue.severity, issue.code, issue.message
        )
        .map_err(output_error)?;
    }
    if show_text {
        writeln!(out, "\nExtracted text:\n{}", report.extracted_text).map_err(output_error)?;
    }
    Ok(())
}

fn create_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(|error| at_path(parent, error))?;
    }
    Ok(())
}

fn at_path(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

fn output_error(error: io::Error) -> String {
    format!("could not write command output: {error}")
}
