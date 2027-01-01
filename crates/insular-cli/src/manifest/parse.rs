//! Parsing component manifest fields.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use insular_core::Value;

use crate::error::CliError;

pub(super) fn parse_object(source: &str, noun: &str) -> Result<BTreeMap<String, Value>, CliError> {
    let value = insular_core::json::decode(source)?;

    match value {
        Value::Map(map) => Ok(map),
        _ => Err(CliError::message(format!("{noun} must be a JSON object"))),
    }
}

pub(super) fn required_string(
    map: &BTreeMap<String, Value>,
    field: &str,
    findings: &mut Vec<String>,
) -> Option<String> {
    match map.get(field) {
        Some(Value::Str(value)) => Some(value.to_string()),
        Some(_) => {
            findings.push(format!("manifest `{field}` must be a string"));
            None
        }
        None => {
            findings.push(format!("manifest is missing `{field}`"));
            None
        }
    }
}

pub(super) fn parse_dependencies(
    map: &BTreeMap<String, Value>,
    findings: &mut Vec<String>,
) -> Option<Vec<String>> {
    let list = match map.get("dependencies") {
        Some(Value::List(list)) => list,
        Some(_) => {
            findings.push("manifest `dependencies` must be an array".to_string());
            return None;
        }
        None => return Some(Vec::new()),
    };

    let before = findings.len();
    let mut dependencies = Vec::new();

    for (index, item) in list.iter().enumerate() {
        match item {
            Value::Str(value) => dependencies.push(value.to_string()),
            _ => findings.push(format!("dependency at index {index} must be a string")),
        }
    }

    (findings.len() == before).then_some(dependencies)
}

pub(super) fn parse_files(
    map: &BTreeMap<String, Value>,
    findings: &mut Vec<String>,
) -> Option<BTreeMap<String, String>> {
    let files = match map.get("files") {
        Some(Value::Map(files)) => files,
        Some(_) => {
            findings.push("manifest `files` must be an object".to_string());
            return None;
        }
        None => {
            findings.push("manifest is missing `files`".to_string());
            return None;
        }
    };

    let before = findings.len();
    let mut out = BTreeMap::new();

    for (name, value) in files {
        let is_safe_name = is_safe_relative_path(name);

        if !is_safe_name {
            findings.push(format!(
                "manifest file name `{name}` must be a relative path without `..`"
            ));
        }

        match value {
            Value::Str(hash) if is_safe_name => {
                out.insert(name.clone(), hash.to_string());
            }
            Value::Str(_) => {}
            _ => findings.push(format!("hash for `{name}` must be a string")),
        }
    }

    (findings.len() == before).then_some(out)
}

fn is_safe_relative_path(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('\\')
        && Path::new(name)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}
