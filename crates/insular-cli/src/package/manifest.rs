//! Package manifest parsing and serialization.

use std::collections::BTreeMap;

use crate::error::CliError;

pub(super) fn dependencies_json(deps: &[String]) -> String {
    if deps.is_empty() {
        String::new()
    } else {
        let items = deps
            .iter()
            .map(|d| format!("{d:?}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(",\"dependencies\":[{items}]")
    }
}

pub(super) fn parse_manifest(source: &str) -> Result<(String, String, Vec<String>), CliError> {
    let value = insular_core::json::decode(source)?;
    let insular_core::Value::Map(map) = value else {
        return Err(CliError::message("manifest must be a JSON object"));
    };

    let name = match map.get("name") {
        Some(insular_core::Value::Str(s)) => s.to_string(),
        Some(_) => return Err(CliError::message("manifest `name` must be a string")),
        None => return Err(CliError::message("manifest is missing `name`")),
    };

    let version = match map.get("version") {
        Some(insular_core::Value::Str(s)) => s.to_string(),
        Some(_) => return Err(CliError::message("manifest `version` must be a string")),
        None => return Err(CliError::message("manifest is missing `version`")),
    };

    let dependencies = match map.get("dependencies") {
        Some(insular_core::Value::List(list)) => {
            let mut out = Vec::new();

            for (i, item) in list.iter().enumerate() {
                match item {
                    insular_core::Value::Str(s) => out.push(s.to_string()),
                    _ => {
                        return Err(CliError::message(format!(
                            "dependency at index {i} must be a string"
                        )));
                    }
                }
            }
            out
        }
        Some(_) => {
            return Err(CliError::message(
                "manifest `dependencies` must be an array",
            ));
        }
        None => Vec::new(),
    };

    Ok((name, version, dependencies))
}

pub(super) struct VersionManifest {
    pub(super) name: String,
    pub(super) version: String,
    pub(super) hash: String,
    pub(super) files: BTreeMap<String, String>,
    pub(super) dependencies: Vec<String>,
}

impl VersionManifest {
    pub(super) fn to_json(&self) -> String {
        let files = self
            .files
            .iter()
            .map(|(k, v)| format!("{k:?}:{v:?}"))
            .collect::<Vec<_>>()
            .join(",");
        let deps = if self.dependencies.is_empty() {
            String::new()
        } else {
            let items = self
                .dependencies
                .iter()
                .map(|d| format!("{d:?}"))
                .collect::<Vec<_>>()
                .join(",");
            format!(",\"dependencies\":[{items}]")
        };
        format!(
            "{{\"name\":{name:?},\"version\":{version:?},\"hash\":{hash:?},\"files\":{{{files}}}{deps}}}",
            name = self.name,
            version = self.version,
            hash = self.hash,
        )
    }
}
