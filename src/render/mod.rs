//! In-memory rendering of bilingual Harvard CVs and cover letters.

mod input;

use serde_json::Value;
use thiserror::Error;
use typst::foundations::{Bytes, Dict, IntoValue};
use typst_as_lib::{TypstEngine, TypstTemplateMainFile};
use typst_layout::PagedDocument;

use crate::domain::{CoverLetter, CvDocument, DomainError, Language};

const CV_TEMPLATE: &str = include_str!("../../templates/harvard.typ");
const LETTER_TEMPLATE: &str = include_str!("../../templates/letter.typ");
const FONTS: [&[u8]; 8] = [
    include_bytes!("../../assets/fonts/LiberationSerif-Regular.ttf"),
    include_bytes!("../../assets/fonts/LiberationSerif-Bold.ttf"),
    include_bytes!("../../assets/fonts/LiberationSerif-Italic.ttf"),
    include_bytes!("../../assets/fonts/LiberationSerif-BoldItalic.ttf"),
    include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf"),
    include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../../assets/fonts/LiberationSans-Italic.ttf"),
    include_bytes!("../../assets/fonts/LiberationSans-BoldItalic.ttf"),
];

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("invalid CV document: {0}")]
    InvalidDocument(#[from] DomainError),
    #[error("could not compile the Harvard template: {0}")]
    Compile(#[from] typst_as_lib::TypstAsLibError),
    #[error("invalid cover letter: {0}")]
    InvalidLetter(DomainError),
    #[error("could not compile the cover letter template: {0}")]
    CompileLetter(typst_as_lib::TypstAsLibError),
    #[error("could not export the PDF: {0}")]
    Export(String),
}

#[derive(Debug)]
pub struct RenderedPdf {
    pub bytes: Vec<u8>,
    pub page_count: usize,
}

/// Render all pages of a validated CV without reading or writing any files.
pub fn render_pdf(doc: &CvDocument, language: Language) -> Result<RenderedPdf, RenderError> {
    doc.validate()?;
    let data = input::localize(doc, language)?;
    compile_pdf(CV_TEMPLATE, "cv", data, RenderError::Compile)
}

/// Render all pages of a validated cover letter without reading or writing files.
pub fn render_letter_pdf(
    doc: &CoverLetter,
    language: Language,
) -> Result<RenderedPdf, RenderError> {
    doc.validate().map_err(RenderError::InvalidLetter)?;
    let data = input::localize_letter(doc, language);
    compile_pdf(LETTER_TEMPLATE, "letter", data, RenderError::CompileLetter)
}

fn compile_pdf(
    template: &'static str,
    key: &str,
    data: Value,
    compile_error: fn(typst_as_lib::TypstAsLibError) -> RenderError,
) -> Result<RenderedPdf, RenderError> {
    // Pass user content as data rather than interpolating it into Typst source.
    let mut inputs = Dict::new();
    inputs.insert(
        key.into(),
        Bytes::new(data.to_string().into_bytes()).into_value(),
    );
    let engine: TypstEngine<TypstTemplateMainFile> = TypstEngine::builder()
        .main_file(template)
        .fonts(FONTS)
        .build();
    let paged: PagedDocument = engine
        .compile_with_input(inputs)
        .output
        .map_err(compile_error)?;
    let page_count = paged.pages().len();
    let bytes = typst_pdf::pdf(&paged, &Default::default()).map_err(|errors| {
        RenderError::Export(
            errors
                .iter()
                .map(|error| error.message.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;

    Ok(RenderedPdf { bytes, page_count })
}
