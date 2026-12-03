use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::validation::{
    invalid, validate_email, validate_links, validate_optional_text, validate_phone, validate_texts,
};
use super::{DomainError, Link, LocalizedText};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CoverLetter {
    pub name: LocalizedText,
    pub location: Option<LocalizedText>,
    pub email: Option<String>,
    pub phone: Option<String>,
    #[serde(default)]
    pub links: Vec<Link>,
    pub date: Option<LocalizedText>,
    pub recipient: Option<LocalizedText>,
    pub subject: LocalizedText,
    pub salutation: LocalizedText,
    #[schemars(length(min = 1))]
    pub paragraphs: Vec<LocalizedText>,
    pub closing: LocalizedText,
}

impl CoverLetter {
    /// Parse a plain or bilingual cover letter and validate its fields.
    pub fn from_yaml(input: &str) -> Result<Self, DomainError> {
        let letter: Self = serde_saphyr::from_str(input)?;
        letter.validate()?;
        Ok(letter)
    }

    /// Validate a letter loaded through Serde or constructed in memory.
    pub fn validate(&self) -> Result<(), DomainError> {
        self.name.validate("name")?;
        validate_optional_text(self.location.as_ref(), "location")?;
        if let Some(email) = &self.email {
            validate_email(email)?;
        }
        if let Some(phone) = &self.phone {
            validate_phone(phone)?;
        }
        validate_links(&self.links)?;
        validate_optional_text(self.date.as_ref(), "date")?;
        validate_optional_text(self.recipient.as_ref(), "recipient")?;
        self.subject.validate("subject")?;
        self.salutation.validate("salutation")?;
        if self.paragraphs.is_empty() {
            return Err(invalid("paragraphs", "must contain at least one paragraph"));
        }
        validate_texts(&self.paragraphs, "paragraphs")?;
        self.closing.validate("closing")?;
        Ok(())
    }
}
