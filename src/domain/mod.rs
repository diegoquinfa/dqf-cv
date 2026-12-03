//! Bilingual CV documents, variant overlays, and cover letters.

mod document;
mod letter;
mod locale;
mod validation;
mod variant;

pub use document::{
    Certification, CvDocument, CvLanguage, Education, Experience, Font, Link, Project, Settings,
    SkillGroup, Skills,
};
pub use letter::CoverLetter;
pub use locale::{Date, DateRange, Language, LocalizedText, Section};
pub use validation::DomainError;
pub use variant::{CvFilter, CvVariant, SettingsOverride};
