use std::collections::HashSet;

use schemars::{JsonSchema, Schema, schema_for};
use serde::{Deserialize, Serialize};

use super::validation::{
    invalid, nonblank, validate_dates, validate_max_pages, validate_optional_text, validate_skills,
    validate_strings, validate_texts, validate_web_link,
};
use super::{Date, DomainError, Language, LocalizedText};

pub type Skills = Vec<SkillGroup>;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillGroup {
    pub id: Option<String>,
    pub category: LocalizedText,
    pub items: Vec<LocalizedText>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CvDocument {
    pub name: LocalizedText,
    pub headline: LocalizedText,
    pub location: LocalizedText,
    pub email: String,
    pub phone: String,
    pub links: Vec<Link>,
    pub summary: LocalizedText,
    pub experience: Vec<Experience>,
    pub skills: Skills,
    pub education: Vec<Education>,
    pub languages: Vec<CvLanguage>,
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub certifications: Vec<Certification>,
    #[serde(default)]
    pub settings: Settings,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub label: LocalizedText,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Experience {
    pub id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub company: Option<LocalizedText>,
    pub role: Option<LocalizedText>,
    pub location: Option<LocalizedText>,
    pub work_mode: Option<LocalizedText>,
    pub start: Option<Date>,
    pub end: Option<Date>,
    #[serde(default)]
    pub bullets: Vec<LocalizedText>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Education {
    pub institution: LocalizedText,
    pub degree: LocalizedText,
    pub location: Option<LocalizedText>,
    pub start: Option<Date>,
    pub end: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<LocalizedText>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bullets: Vec<LocalizedText>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CvLanguage {
    pub name: LocalizedText,
    pub level: LocalizedText,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub name: LocalizedText,
    pub description: Option<LocalizedText>,
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url_label: Option<LocalizedText>,
    #[serde(default)]
    pub bullets: Vec<LocalizedText>,
}

impl Project {
    /// Resolve the visible link text without changing the URL used as the destination.
    pub fn visible_url_label(&self, language: Language) -> Option<&str> {
        let url = self.url.as_deref()?;
        if let Some(label) = &self.url_label {
            return Some(label.resolve(language));
        }
        let short = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or(url);
        Some(
            short
                .strip_prefix("www.")
                .unwrap_or(short)
                .trim_end_matches('/'),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Certification {
    pub name: LocalizedText,
    pub issuer: Option<LocalizedText>,
    pub date: Option<Date>,
    pub url: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    #[default]
    Serif,
    Sans,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[schemars(range(min = 1))]
    pub max_pages: u32,
    pub font: Font,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_pages: 1,
            font: Font::default(),
        }
    }
}

impl CvDocument {
    /// Parse YAML and check both its structure and domain rules.
    pub fn from_yaml(input: &str) -> Result<Self, DomainError> {
        let document: Self = serde_saphyr::from_str(input)?;
        document.validate()?;
        Ok(document)
    }

    /// Describe the payload shape. Cross-field checks still require `validate`.
    pub fn json_schema() -> Schema {
        schema_for!(Self)
    }

    /// Validate a document loaded through Serde or constructed in memory.
    pub fn validate(&self) -> Result<(), DomainError> {
        self.name.validate("name")?;
        self.headline.validate("headline")?;
        self.location.validate("location")?;
        self.summary.validate("summary")?;

        let valid_email = self.email.split_once('@').is_some_and(|(local, host)| {
            !local.is_empty() && !host.is_empty() && !host.contains('@')
        });
        if !valid_email
            || self
                .email
                .contains(|c: char| c.is_whitespace() || c.is_control())
        {
            return Err(invalid(
                "email",
                "must contain one @ with text on both sides and no whitespace",
            ));
        }
        if !self.phone.bytes().any(|c| c.is_ascii_digit())
            || !self
                .phone
                .bytes()
                .all(|c| c.is_ascii_digit() || b"+-(). xX#".contains(&c))
        {
            return Err(invalid(
                "phone",
                "must contain digits and only phone punctuation or spaces",
            ));
        }
        for (index, link) in self.links.iter().enumerate() {
            link.label.validate(&format!("links[{index}].label"))?;
            validate_web_link(&link.url, &format!("links[{index}].url"))?;
        }

        let mut ids = HashSet::new();
        for (index, experience) in self.experience.iter().enumerate() {
            let path = format!("experience[{index}]");
            if let Some(id) = &experience.id {
                let id_path = format!("{path}.id");
                nonblank(id, &id_path)?;
                if !ids.insert(id) {
                    return Err(invalid(id_path, "duplicate experience id"));
                }
            }
            experience.validate(&path)?;
        }
        validate_skills(&self.skills)?;
        for (index, education) in self.education.iter().enumerate() {
            let path = format!("education[{index}]");
            education
                .institution
                .validate(&format!("{path}.institution"))?;
            education.degree.validate(&format!("{path}.degree"))?;
            validate_optional_text(education.location.as_ref(), &format!("{path}.location"))?;
            validate_dates(education.start, education.end, &path)?;
            validate_optional_text(
                education.description.as_ref(),
                &format!("{path}.description"),
            )?;
            validate_texts(&education.bullets, &format!("{path}.bullets"))?;
        }
        for (index, language) in self.languages.iter().enumerate() {
            language
                .name
                .validate(&format!("languages[{index}].name"))?;
            language
                .level
                .validate(&format!("languages[{index}].level"))?;
        }
        for (index, project) in self.projects.iter().enumerate() {
            let path = format!("projects[{index}]");
            project.name.validate(&format!("{path}.name"))?;
            validate_optional_text(project.description.as_ref(), &format!("{path}.description"))?;
            if let Some(url) = &project.url {
                validate_web_link(url, &format!("{path}.url"))?;
            } else if project.url_label.is_some() {
                return Err(invalid(format!("{path}.url_label"), "requires url"));
            }
            validate_optional_text(project.url_label.as_ref(), &format!("{path}.url_label"))?;
            validate_texts(&project.bullets, &format!("{path}.bullets"))?;
        }
        for (index, certification) in self.certifications.iter().enumerate() {
            let path = format!("certifications[{index}]");
            certification.name.validate(&format!("{path}.name"))?;
            validate_optional_text(certification.issuer.as_ref(), &format!("{path}.issuer"))?;
            if let Some(date) = certification.date {
                date.validate(&format!("{path}.date"))?;
            }
            if let Some(url) = &certification.url {
                validate_web_link(url, &format!("{path}.url"))?;
            }
        }
        validate_max_pages(self.settings.max_pages)
    }
}

impl Experience {
    fn validate(&self, path: &str) -> Result<(), DomainError> {
        for (name, text) in [
            ("company", self.company.as_ref()),
            ("role", self.role.as_ref()),
            ("location", self.location.as_ref()),
            ("work_mode", self.work_mode.as_ref()),
        ] {
            validate_optional_text(text, &format!("{path}.{name}"))?;
        }
        validate_strings(&self.tags, &format!("{path}.tags"))?;
        validate_dates(self.start, self.end, path)?;
        validate_texts(&self.bullets, &format!("{path}.bullets"))
    }
}
