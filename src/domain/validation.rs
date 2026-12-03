use std::collections::HashSet;

use thiserror::Error;

use super::{Date, Link, LocalizedText, SkillGroup};

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid YAML: {}", .0.without_snippet())]
    Yaml(#[from] serde_saphyr::Error),
    #[error("{path}: {message}")]
    InvalidField { path: String, message: &'static str },
}

pub(super) fn invalid(path: impl Into<String>, message: &'static str) -> DomainError {
    DomainError::InvalidField {
        path: path.into(),
        message,
    }
}

pub(super) fn nonblank(value: &str, path: &str) -> Result<(), DomainError> {
    if value.trim().is_empty() {
        return Err(invalid(path, "must not be blank"));
    }
    Ok(())
}

pub(super) fn validate_optional_text(
    value: Option<&LocalizedText>,
    path: &str,
) -> Result<(), DomainError> {
    value.map_or(Ok(()), |text| text.validate(path))
}

pub(super) fn validate_strings(values: &[String], path: &str) -> Result<(), DomainError> {
    for (index, value) in values.iter().enumerate() {
        nonblank(value, &format!("{path}[{index}]"))?;
    }
    Ok(())
}

pub(super) fn validate_texts(values: &[LocalizedText], path: &str) -> Result<(), DomainError> {
    for (index, value) in values.iter().enumerate() {
        value.validate(&format!("{path}[{index}]"))?;
    }
    Ok(())
}

pub(super) fn validate_skills(skills: &[SkillGroup]) -> Result<(), DomainError> {
    let mut ids = HashSet::new();
    for (index, group) in skills.iter().enumerate() {
        let path = format!("skills[{index}]");
        if let Some(id) = &group.id {
            let id_path = format!("{path}.id");
            nonblank(id, &id_path)?;
            if !ids.insert(id) {
                return Err(invalid(id_path, "duplicate skill group id"));
            }
        }
        group.category.validate(&format!("{path}.category"))?;
        validate_texts(&group.items, &format!("{path}.items"))?;
    }
    Ok(())
}

pub(super) fn validate_max_pages(max_pages: u32) -> Result<(), DomainError> {
    if max_pages == 0 {
        return Err(invalid("settings.max_pages", "must be at least 1"));
    }
    Ok(())
}

pub(super) fn validate_dates(
    start: Option<Date>,
    end: Option<Date>,
    path: &str,
) -> Result<(), DomainError> {
    if let Some(date) = start {
        date.validate(&format!("{path}.start"))?;
    }
    if let Some(date) = end {
        date.validate(&format!("{path}.end"))?;
        if start.is_some_and(|start| {
            date.year < start.year
                || (date.year == start.year
                    && date
                        .month
                        .zip(start.month)
                        .is_some_and(|(end, start)| end < start))
        }) {
            return Err(invalid(format!("{path}.end"), "must not precede start"));
        }
    }
    Ok(())
}

pub(super) fn validate_web_link(value: &str, path: &str) -> Result<(), DomainError> {
    let has_authority = value.split_once("://").is_some_and(|(scheme, rest)| {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        matches!(scheme, "https" | "http") && !authority.is_empty()
    });
    if !has_authority || value.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(invalid(path, "must be an absolute HTTP or HTTPS URL"));
    }
    Ok(())
}

pub(super) fn validate_email(value: &str) -> Result<(), DomainError> {
    let valid_email = value
        .split_once('@')
        .is_some_and(|(local, host)| !local.is_empty() && !host.is_empty() && !host.contains('@'));
    if !valid_email || value.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(invalid(
            "email",
            "must contain one @ with text on both sides and no whitespace",
        ));
    }
    Ok(())
}

pub(super) fn validate_phone(value: &str) -> Result<(), DomainError> {
    if !value.bytes().any(|c| c.is_ascii_digit())
        || !value
            .bytes()
            .all(|c| c.is_ascii_digit() || b"+-(). xX#".contains(&c))
    {
        return Err(invalid(
            "phone",
            "must contain digits and only phone punctuation or spaces",
        ));
    }
    Ok(())
}

pub(super) fn validate_links(links: &[Link]) -> Result<(), DomainError> {
    for (index, link) in links.iter().enumerate() {
        link.label.validate(&format!("links[{index}].label"))?;
        validate_web_link(&link.url, &format!("links[{index}].url"))?;
    }
    Ok(())
}
