//! Bilingual CV documents and their variant overlays.

mod document;
mod locale;
mod validation;
mod variant;

pub use document::{
    Certification, CvDocument, CvLanguage, Education, Experience, Font, Link, Project, Settings,
    SkillGroup, Skills,
};
pub use locale::{Date, DateRange, Language, LocalizedText, Section};
pub use validation::DomainError;
pub use variant::{CvFilter, CvVariant, SettingsOverride};
