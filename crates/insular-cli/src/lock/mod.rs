//! The `insular.lock.json` format and operations.
//!
//! The lock file records every component installed via `insular component add`, its source
//! URL, version, component hash and which other installed components depend on
//! it. It also stores the dependency graph of installed components.

mod entry;
mod json;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::CliError;

/// Current lock file schema version.
pub(super) const LOCK_VERSION: i64 = 1;

/// File name used for the lock file in a project root.
pub const LOCK_FILE_NAME: &str = "insular.lock.json";

/// A single installed component entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockEntry {
    /// Component name.
    pub name: String,

    /// Installed version.
    pub version: String,

    /// Source URL or path used to add the component.
    pub source: String,

    /// Resolved git revision (commit SHA) when the source is a git repository.
    pub revision: Option<String>,

    /// Component-level hash from the version manifest.
    pub hash: String,

    /// Keys of installed components that depend on this one.
    pub dependents: Vec<String>,
}

/// The parsed lock file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockFile {
    /// Installed components keyed by `name@version`.
    pub components: BTreeMap<String, LockEntry>,

    /// Dependency graph: key -> list of dependency keys.
    pub graph: BTreeMap<String, Vec<String>>,
}

impl LockFile {
    /// Return an empty lock file.
    pub fn empty() -> Self {
        Self {
            components: BTreeMap::new(),
            graph: BTreeMap::new(),
        }
    }

    /// Load a lock file from disk, returning an empty one if it does not exist.
    pub fn load(path: &Path) -> Result<Self, CliError> {
        if !path.is_file() {
            return Ok(Self::empty());
        }

        let source = std::fs::read_to_string(path).map_err(|err| CliError::read(path, err))?;
        Self::from_json(&source)
    }

    /// Save the lock file to disk.
    pub fn save(&self, path: &Path) -> Result<(), CliError> {
        let parent = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent).map_err(|err| CliError::create(parent, err))?;
        std::fs::write(path, self.to_json().into_bytes())
            .map_err(|err| CliError::write(path, err))?;
        Ok(())
    }

    /// Build the canonical key for a component name and version.
    pub fn key(name: &str, version: &str) -> String {
        format!("{name}@{version}")
    }

    /// Return the lock file path inside a components directory.
    pub fn path_in(components_dir: &Path) -> PathBuf {
        components_dir.join(LOCK_FILE_NAME)
    }

    /// Add or update a component entry and its outgoing edges.
    pub fn add_component(&mut self, entry: LockEntry, dependencies: &[String]) {
        let key = Self::key(&entry.name, &entry.version);
        self.components.insert(key.clone(), entry);
        self.graph
            .insert(key, dependencies.iter().map(|s| s.to_string()).collect());
    }
}
