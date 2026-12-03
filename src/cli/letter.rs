use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand, value_parser};

use crate::ats::audit_rendered_letter;
use crate::domain::CoverLetter;
use crate::render::render_letter_pdf;

use super::{
    OutputLanguage, at_path, audit_exit, create_parent, help, output_error, print_report,
    protect_inputs,
};

const STARTER: &str = include_str!("../../templates/letter.yaml");

#[derive(Subcommand)]
pub(super) enum LetterCommand {
    #[command(about = "Create an editable cover letter YAML.", after_long_help = help::LETTER_INIT)]
    Init {
        #[arg(value_name = "YAML", default_value = "letter.yaml")]
        path: PathBuf,
    },
    #[command(about = "Render and audit a cover letter from YAML.", after_long_help = help::LETTER_BUILD)]
    Build(LetterBuildArgs),
}

#[derive(Args)]
pub(super) struct LetterBuildArgs {
    #[arg(long, value_name = "YAML", help = "Cover letter YAML")]
    input: PathBuf,
    #[arg(long, value_enum, help = "PDF language")]
    lang: OutputLanguage,
    #[arg(long, value_name = "PDF", help = "Output PDF path")]
    out: PathBuf,
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = value_parser!(u32).range(1..), help = "Maximum PDF pages")]
    max_pages: u32,
    #[arg(long, help = "Print the audit as JSON")]
    json: bool,
}

pub(super) fn execute(command: LetterCommand) -> Result<ExitCode, String> {
    match command {
        LetterCommand::Init { path } => {
            init(&path)?;
            writeln!(io::stdout().lock(), "Created {}", path.display()).map_err(output_error)?;
            Ok(ExitCode::SUCCESS)
        }
        LetterCommand::Build(args) => build(args),
    }
}

fn init(path: &Path) -> Result<(), String> {
    create_parent(path)?;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(STARTER.as_bytes()))
        .map_err(|error| at_path(path, error))
}

fn build(args: LetterBuildArgs) -> Result<ExitCode, String> {
    let yaml = fs::read_to_string(&args.input).map_err(|error| at_path(&args.input, error))?;
    let letter = CoverLetter::from_yaml(&yaml).map_err(|error| at_path(&args.input, error))?;
    protect_inputs(&args.out, [args.input.as_path()])?;

    let language = args.lang.into();
    let pdf = render_letter_pdf(&letter, language).map_err(|error| at_path(&args.input, error))?;
    let report = audit_rendered_letter(&pdf.bytes, &letter, language, args.max_pages)
        .map_err(|error| at_path(&args.out, error))?;
    if report.passed {
        create_parent(&args.out)?;
        fs::write(&args.out, &pdf.bytes).map_err(|error| at_path(&args.out, error))?;
    }
    print_report(&args.out, &report, args.json, false)?;
    Ok(audit_exit(report.passed))
}
