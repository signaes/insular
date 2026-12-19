//! Custom property maps and token parsing.

use super::declarations::{DeclKind, scan_declarations};
use super::source::CleanSource;

/// A custom property definition with its source position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CustomProperty {
    /// Property name including the leading `--`.
    pub(super) name: String,
    /// Trimmed property value.
    pub(super) value: String,
    /// 1-based source line.
    pub(super) line: usize,
    /// 1-based source column.
    pub(super) column: usize,
}

/// Ordered custom-property map with last-write-wins values.
#[derive(Clone, Debug, Default)]
pub(super) struct CustomProperties {
    entries: Vec<CustomProperty>,
}

impl CustomProperties {
    /// Insert or update a property, preserving first-definition order.
    pub(super) fn insert(&mut self, property: CustomProperty) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|entry| entry.name == property.name)
        {
            existing.value = property.value;
            existing.line = property.line;
            existing.column = property.column;
            return;
        }

        self.entries.push(property);
    }

    /// Look up a property value by name.
    pub(super) fn get(&self, name: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.value.as_str())
    }

    /// Whether a property is defined.
    pub(super) fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Whether no properties are defined.
    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Iterate properties in definition order.
    pub(super) fn iter(&self) -> impl Iterator<Item = &CustomProperty> {
        self.entries.iter()
    }

    /// Position of a property definition.
    pub(super) fn position(&self, name: &str) -> Option<(usize, usize)> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| (entry.line, entry.column))
    }

    /// Merge override properties on top of a copy of these properties.
    pub(super) fn merged_with(&self, overrides: &CustomProperties) -> CustomProperties {
        let mut merged = self.clone();

        for property in overrides.iter() {
            merged.insert(property.clone());
        }

        merged
    }
}

/// Parse custom properties from a source string.
#[cfg(test)]
pub(super) fn parse_custom_properties(source: &str) -> CustomProperties {
    parse_custom_properties_clean(&CleanSource::new(source))
}

/// Parse custom properties from cleaned source.
pub(super) fn parse_custom_properties_clean(clean: &CleanSource) -> CustomProperties {
    parse_custom_properties_before(clean, clean.text().len())
}

/// Parse custom properties whose declarations start before `limit`.
pub(super) fn parse_custom_properties_before(
    clean: &CleanSource,
    limit: usize,
) -> CustomProperties {
    let mut properties = CustomProperties::default();

    for raw in scan_declarations(clean, DeclKind::Custom, limit) {
        let (line, column) = clean.line_col(raw.property_start);
        properties.insert(CustomProperty {
            name: raw.property,
            value: raw.value,
            line,
            column,
        });
    }

    properties
}
