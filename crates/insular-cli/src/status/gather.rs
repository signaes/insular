//! Collecting project status from the filesystem and lockfile.

use std::path::Path;

use insular::site::{components, config};

use crate::error::CliError;
use crate::lock::{LOCK_FILE_NAME, LockFile};

use super::pending::pending_snapshots;
use super::report::relative_to;
use super::{AliasStatus, ComponentStatus, LockStatus, StatusResult};

pub(super) fn gather_status(dir: &Path) -> Result<StatusResult, CliError> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| CliError::io(format!("cannot resolve `{}`", dir.display()), err))?;

    let config = config::load(&root)?;
    let components_dir = root.join("components");

    let component_entries = if components_dir.is_dir() {
        components::discover(&components_dir)
    } else {
        Vec::new()
    };

    let component_status: Vec<ComponentStatus> = component_entries
        .iter()
        .map(|entry| {
            let relative =
                components::relative_path(&components_dir, &entry.html_path).unwrap_or_default();
            let shape = if relative.contains('/') {
                "directory"
            } else {
                "flat"
            };

            ComponentStatus {
                name: entry.name.clone(),
                path: relative,
                shape,
                has_css: entry.css_path.is_some(),
                has_js: entry.js_path.is_some(),
            }
        })
        .collect();

    let aliases: Vec<AliasStatus> = config
        .aliases
        .iter()
        .map(|(alias, path)| AliasStatus {
            alias: alias.clone(),
            path: relative_to(&root, path),
        })
        .collect();

    let themes: Vec<String> = config
        .theme
        .iter()
        .map(|path| relative_to(&root, path))
        .collect();

    let lock = if components_dir.is_dir() {
        LockFile::load(&components_dir.join(LOCK_FILE_NAME)).map(|lock| {
            lock.components
                .values()
                .map(|entry| LockStatus {
                    name: entry.name.clone(),
                    version: entry.version.clone(),
                    source: entry.source.clone(),
                    hash: entry.hash.clone(),
                    dependents: entry.dependents.clone(),
                })
                .collect()
        })?
    } else {
        Vec::new()
    };

    let pending_snapshots = if components_dir.is_dir() {
        pending_snapshots(&components_dir, &component_entries)?
    } else {
        Vec::new()
    };

    Ok(StatusResult {
        ok: true,
        root: root.display().to_string(),
        components: component_status,
        aliases,
        themes,
        lock,
        pending_snapshots,
    })
}
