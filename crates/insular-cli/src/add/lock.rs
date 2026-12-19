//! Lockfile helpers and manifest serialization for component installs.

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::CliError;
use crate::lock::{LockEntry, LockFile};

use super::fetch::ResolvedSource;
use super::source::Source;

pub(super) fn lock_source_and_revision(
    source: &Source,
    resolved: &ResolvedSource,
) -> (String, Option<String>) {
    if let Some(sha) = resolved.git_sha() {
        (source.canonical_with_revision(sha), Some(sha.to_string()))
    } else {
        (source.canonical(), None)
    }
}

pub(crate) fn validate_as_name(name: &str) -> Result<(), CliError> {
    insular_core::template::analyze::validate_tag_name(name)
        .map_err(|message| CliError::message(format!("invalid `--as` name `{name}`: {message}")))
}

pub(super) fn check_local_collision(
    components_dir: &Path,
    name: &str,
    lock: &LockFile,
) -> Result<(), CliError> {
    let component_dir = components_dir.join(name);

    if !component_dir.join("manifest.json").is_file() {
        return Ok(());
    }

    let is_third_party = lock.components.values().any(|entry| entry.name == name);

    if is_third_party {
        return Ok(());
    }

    Err(CliError::message(format!(
        "component `{name}` already exists locally in `{}`; rename or remove it before adding a remote component with the same name",
        component_dir.display()
    )))
}

pub(super) fn find_existing_by_source(
    lock: &LockFile,
    source: &Source,
    as_name: Option<&str>,
) -> Option<ExistingEntry> {
    lock.components.values().find_map(|entry| {
        matches_query(entry, source, as_name).then(|| ExistingEntry {
            key: LockFile::key(&entry.name, &entry.version),
            name: entry.name.clone(),
            version: entry.version.clone(),
            source: entry.source.clone(),
        })
    })
}

pub(super) fn find_parent_install(
    parent: Option<&str>,
    lock: &LockFile,
    source: &Source,
    as_name: Option<&str>,
) -> Option<(String, ExistingEntry)> {
    let parent_key = parent?;
    let entry = find_existing_by_source(lock, source, as_name)?;
    Some((parent_key.to_string(), entry))
}

fn matches_query(entry: &LockEntry, source: &Source, as_name: Option<&str>) -> bool {
    let source_matches = entry.source == source.canonical();
    let name_matches = as_name.is_none_or(|name| entry.name == name);
    source_matches && name_matches
}

pub(super) struct ExistingEntry {
    pub(super) key: String,
    pub(super) name: String,
    pub(super) version: String,
    pub(super) source: String,
}

pub(super) fn add_dependent(lock: &mut LockFile, key: &str, parent_key: &str) {
    let Some(entry) = lock.components.get_mut(key) else {
        return;
    };
    let parent = parent_key.to_string();

    if entry.dependents.contains(&parent) {
        return;
    }

    entry.dependents.push(parent);
}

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
