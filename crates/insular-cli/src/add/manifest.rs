//! Manifest parsing and resolution for component sources.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use crate::error::CliError;

use super::fetch::ResolvedSource;

pub(crate) struct ResolvedManifest {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) component_hash: String,
    pub(crate) files: BTreeMap<String, String>,
    pub(crate) dependencies: Vec<String>,
}

pub(crate) fn resolve_manifests(source: &ResolvedSource) -> Result<ResolvedManifest, CliError> {
    let version = match &source.version {
        Some(v) => v.clone(),
        None => {
            let root_source = source.root_manifest()?;
            let (_, default_version, _) = parse_manifest(&root_source)?;
            default_version
        }
    };

    let version_source = source.version_manifest(&version)?;
    let resolved = parse_version_manifest(&version_source)?;

    if resolved.version != version {
        return Err(CliError::message(format!(
            "version manifest claims version `{}` but requested `{version}`",
            resolved.version
        )));
    }

    Ok(resolved)
}

pub(crate) fn parse_manifest(source: &str) -> Result<(String, String, Vec<String>), CliError> {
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

pub(crate) fn parse_version_manifest(source: &str) -> Result<ResolvedManifest, CliError> {
    let value = insular_core::json::decode(source)?;
    let insular_core::Value::Map(map) = value else {
        return Err(CliError::message("version manifest must be a JSON object"));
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

    let component_hash = match map.get("hash") {
        Some(insular_core::Value::Str(s)) => s.to_string(),
        Some(_) => return Err(CliError::message("manifest `hash` must be a string")),
        None => return Err(CliError::message("manifest is missing `hash`")),
    };

    let files = match map.get("files") {
        Some(insular_core::Value::Map(files)) => {
            let mut out = BTreeMap::new();

            for (k, v) in files {
                validate_manifest_file_name(k)?;

                match v {
                    insular_core::Value::Str(s) => {
                        out.insert(k.clone(), s.to_string());
                    }
                    _ => {
                        return Err(CliError::message(format!(
                            "hash for `{k}` must be a string"
                        )));
                    }
                }
            }
            out
        }
        Some(_) => return Err(CliError::message("manifest `files` must be an object")),
        None => return Err(CliError::message("manifest is missing `files`")),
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

    Ok(ResolvedManifest {
        name,
        version,
        component_hash,
        files,
        dependencies,
    })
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
