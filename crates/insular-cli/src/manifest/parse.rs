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
) -> Result<String, CliError> {
    match map.get(field) {
        Some(Value::Str(value)) => Ok(value.to_string()),
        Some(_) => Err(CliError::message(format!(
            "manifest `{field}` must be a string"
        ))),
        None => Err(CliError::message(format!("manifest is missing `{field}`"))),
    }
}

pub(super) fn parse_dependencies(map: &BTreeMap<String, Value>) -> Result<Vec<String>, CliError> {
    let list = match map.get("dependencies") {
        Some(Value::List(list)) => list,
        Some(_) => {
            return Err(CliError::message(
                "manifest `dependencies` must be an array",
            ));
        }
        None => return Ok(Vec::new()),
    };

    let mut dependencies = Vec::new();

    for (index, item) in list.iter().enumerate() {
        match item {
            Value::Str(value) => dependencies.push(value.to_string()),
            _ => {
                return Err(CliError::message(format!(
                    "dependency at index {index} must be a string"
                )));
            }
        }
    }

    Ok(dependencies)
}

pub(super) fn parse_files(
    map: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, String>, CliError> {
    let files = match map.get("files") {
        Some(Value::Map(files)) => files,
        Some(_) => return Err(CliError::message("manifest `files` must be an object")),
        None => return Err(CliError::message("manifest is missing `files`")),
    };

    let mut out = BTreeMap::new();

    for (name, value) in files {
        validate_manifest_file_name(name)?;

        match value {
            Value::Str(hash) => {
                out.insert(name.clone(), hash.to_string());
            }
            _ => {
                return Err(CliError::message(format!(
                    "hash for `{name}` must be a string"
                )));
            }
        }
    }

    Ok(out)
}

fn validate_manifest_file_name(name: &str) -> Result<(), CliError> {
    let is_safe_relative_path = !name.is_empty()
        && !name.contains('\\')
        && Path::new(name)
            .components()
            .all(|component| matches!(component, Component::Normal(_)));

    if is_safe_relative_path {
        return Ok(());
    }

    Err(CliError::message(format!(
        "manifest file name `{name}` must be a relative path without `..`"
    )))
}
