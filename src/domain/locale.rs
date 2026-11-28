use std::fmt;

use schemars::JsonSchema;
use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};

use super::validation::{DomainError, invalid, nonblank, validate_dates};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Es,
    En,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum LocalizedText {
    Bilingual { es: String, en: String },
    Plain(String),
}

impl<'de> Deserialize<'de> for LocalizedText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TextVisitor;

        impl<'de> Visitor<'de> for TextVisitor {
            type Value = LocalizedText;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a string or an object with both es and en translations")
            }

            fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Self::Value, E> {
                Ok(LocalizedText::Plain(text.to_owned()))
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                // Preserve missing/unknown-field errors instead of collapsing them
                // into Serde's generic untagged enum mismatch.
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Translations {
                    es: String,
                    en: String,
                }

                let Translations { es, en } =
                    Translations::deserialize(MapAccessDeserializer::new(map))?;
                Ok(LocalizedText::Bilingual { es, en })
            }
        }

        deserializer.deserialize_any(TextVisitor)
    }
}

impl LocalizedText {
    pub fn resolve(&self, language: Language) -> &str {
        match (self, language) {
            (Self::Bilingual { es, .. }, Language::Es) => es,
            (Self::Bilingual { en, .. }, Language::En) => en,
            (Self::Plain(text), _) => text,
        }
    }

    pub(super) fn validate(&self, path: &str) -> Result<(), DomainError> {
        match self {
            Self::Bilingual { es, en } => {
                nonblank(es, &format!("{path}.es"))?;
                nonblank(en, &format!("{path}.en"))
            }
            Self::Plain(text) => nonblank(text, path),
        }
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Date {
    #[schemars(range(min = 1, max = 9999))]
    pub year: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1, max = 12))]
    pub month: Option<u8>,
}

impl Date {
    pub fn format(self, language: Language) -> Result<String, DomainError> {
        self.validate("date")?;
        Ok(self.localized(language))
    }

    pub(super) fn validate(self, path: &str) -> Result<(), DomainError> {
        if !(1..=9999).contains(&self.year) {
            return Err(invalid(
                format!("{path}.year"),
                "must be between 1 and 9999",
            ));
        }
        if self.month.is_some_and(|month| !(1..=12).contains(&month)) {
            return Err(invalid(format!("{path}.month"), "must be between 1 and 12"));
        }
        Ok(())
    }

    fn localized(self, language: Language) -> String {
        let Some(month) = self.month else {
            return format!("{:04}", self.year);
        };
        let months = match language {
            Language::En => [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ],
            Language::Es => [
                "Ene.", "Feb.", "Mar.", "Abr.", "May.", "Jun.", "Jul.", "Ago.", "Sep.", "Oct.",
                "Nov.", "Dic.",
            ],
        };
        format!("{} {}", months[usize::from(month - 1)], self.year)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    pub start: Date,
    pub end: Option<Date>,
}

impl DateRange {
    pub fn format(self, language: Language) -> Result<String, DomainError> {
        validate_dates(Some(self.start), self.end, "date_range")?;
        let present = match language {
            Language::Es => "Actualidad",
            Language::En => "Present",
        };
        let end = self
            .end
            .map_or_else(|| present.to_owned(), |date| date.localized(language));
        Ok(format!("{} – {end}", self.start.localized(language)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Summary,
    Experience,
    Skills,
    Education,
    Languages,
    Projects,
    Certifications,
}

impl Section {
    pub fn heading(self, language: Language) -> &'static str {
        let (en, es) = match self {
            Self::Summary => ("Summary", "Resumen"),
            Self::Experience => ("Experience", "Experiencia"),
            Self::Skills => ("Technical Skills", "Habilidades técnicas"),
            Self::Education => ("Education", "Educación"),
            Self::Languages => ("Languages", "Idiomas"),
            Self::Projects => ("Projects", "Proyectos"),
            Self::Certifications => ("Certifications", "Certificaciones"),
        };
        match language {
            Language::Es => es,
            Language::En => en,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_only_date_formats_in_both_languages_and_serializes_without_month() {
        let date: Date = serde_saphyr::from_str("{ year: 2025 }").unwrap();
        assert_eq!(date.format(Language::En).unwrap(), "2025");
        assert_eq!(date.format(Language::Es).unwrap(), "2025");
        assert_eq!(
            serde_json::to_value(date).unwrap(),
            serde_json::json!({ "year": 2025 })
        );
    }

    #[test]
    fn formats_single_dates_and_rejects_invalid_dates_without_panicking() {
        let december = Date {
            year: 2024,
            month: Some(12),
        };
        assert_eq!(december.format(Language::Es).unwrap(), "Dic. 2024");
        assert_eq!(
            Date {
                month: Some(0),
                ..december
            }
            .format(Language::En)
            .unwrap_err()
            .to_string(),
            "date.month: must be between 1 and 12"
        );
        assert_eq!(
            Date {
                year: 0,
                ..december
            }
            .format(Language::Es)
            .unwrap_err()
            .to_string(),
            "date.year: must be between 1 and 9999"
        );
    }

    #[test]
    fn date_range_rejects_reverse_order_and_accepts_same_month() {
        let start = Date {
            year: 2025,
            month: Some(11),
        };
        let previous = Date {
            month: Some(10),
            ..start
        };
        assert_eq!(
            DateRange {
                start,
                end: Some(previous)
            }
            .format(Language::En)
            .unwrap_err()
            .to_string(),
            "date_range.end: must not precede start"
        );
        assert_eq!(
            DateRange {
                start,
                end: Some(start)
            }
            .format(Language::En)
            .unwrap(),
            "Nov 2025 – Nov 2025"
        );
    }
}
