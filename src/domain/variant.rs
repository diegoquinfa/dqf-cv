use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, schema_for};
use serde::{Deserialize, Serialize};

use super::validation::{
    invalid, nonblank, validate_max_pages, validate_optional_text, validate_skills,
    validate_strings, validate_texts,
};
use super::{CvDocument, DomainError, Experience, Font, LocalizedText, Skills};

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CvVariant {
    pub filter: Option<CvFilter>,
    pub headline: Option<LocalizedText>,
    pub summary: Option<LocalizedText>,
    /// Replaces all skill groups in the order supplied, before skill ID filtering.
    pub skills: Option<Skills>,
    /// Replacement bullets keyed by experience ID in the master.
    #[serde(default)]
    pub experience_bullets: BTreeMap<String, Vec<LocalizedText>>,
    pub settings: Option<SettingsOverride>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct CvFilter {
    /// If nonempty, retain experience with any listed ID.
    pub ids: Vec<String>,
    /// If nonempty, also require experience to have any listed tag.
    pub tags: Vec<String>,
    /// If nonempty, retain only skill groups with a listed ID, in their source order.
    pub skill_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SettingsOverride {
    #[schemars(range(min = 1))]
    pub max_pages: Option<u32>,
    pub font: Option<Font>,
}

impl CvVariant {
    /// Parse YAML and validate the overlay independently of any master.
    pub fn from_yaml(input: &str) -> Result<Self, DomainError> {
        let variant: Self = serde_saphyr::from_str(input)?;
        variant.validate()?;
        Ok(variant)
    }

    pub fn json_schema() -> Schema {
        schema_for!(Self)
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        if let Some(filter) = &self.filter {
            validate_strings(&filter.ids, "filter.ids")?;
            validate_strings(&filter.tags, "filter.tags")?;
            validate_strings(&filter.skill_ids, "filter.skill_ids")?;
        }
        validate_optional_text(self.headline.as_ref(), "headline")?;
        validate_optional_text(self.summary.as_ref(), "summary")?;
        if let Some(skills) = &self.skills {
            validate_skills(skills)?;
        }
        for (id, bullets) in &self.experience_bullets {
            nonblank(id, "experience_bullets key")?;
            validate_texts(bullets, &format!("experience_bullets.{id}"))?;
        }
        if let Some(max_pages) = self.settings.and_then(|settings| settings.max_pages) {
            validate_max_pages(max_pages)?;
        }
        Ok(())
    }

    /// Returns a new document without changing the master or reordering retained entries.
    /// Bullet targets must exist in the master, but filtered-out entries stay excluded.
    pub fn apply(&self, master: &CvDocument) -> Result<CvDocument, DomainError> {
        master.validate()?;
        self.validate()?;
        for id in self.experience_bullets.keys() {
            if !master
                .experience
                .iter()
                .any(|entry| entry.id.as_ref() == Some(id))
            {
                return Err(invalid(
                    format!("experience_bullets.{id}"),
                    "no matching experience id in the master CV",
                ));
            }
        }

        let mut result = master.clone();
        if let Some(headline) = &self.headline {
            result.headline.clone_from(headline);
        }
        if let Some(summary) = &self.summary {
            result.summary.clone_from(summary);
        }
        if let Some(skills) = &self.skills {
            result.skills.clone_from(skills);
        }
        if let Some(filter) = &self.filter {
            result
                .experience
                .retain(|entry| filter.matches_experience(entry));
            if !filter.skill_ids.is_empty() {
                result.skills.retain(|group| {
                    group
                        .id
                        .as_ref()
                        .is_some_and(|id| filter.skill_ids.contains(id))
                });
            }
        }
        for entry in &mut result.experience {
            if let Some(bullets) = entry
                .id
                .as_ref()
                .and_then(|id| self.experience_bullets.get(id))
            {
                entry.bullets.clone_from(bullets);
            }
        }
        if let Some(settings) = self.settings {
            result.settings.max_pages = settings.max_pages.unwrap_or(result.settings.max_pages);
            result.settings.font = settings.font.unwrap_or(result.settings.font);
        }
        Ok(result)
    }
}

impl CvFilter {
    fn matches_experience(&self, entry: &Experience) -> bool {
        (self.ids.is_empty() || entry.id.as_ref().is_some_and(|id| self.ids.contains(id)))
            && (self.tags.is_empty() || entry.tags.iter().any(|tag| self.tags.contains(tag)))
    }
}
