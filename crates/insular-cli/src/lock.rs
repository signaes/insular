//! The `insular.lock.json` format and operations.
//!
//! The lock file records every component installed via `insular component add`, its source
//! URL, version, component hash and which other installed components depend on
//! it. It also stores the dependency graph so `remove` and `clear` can find
//! orphans.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Value;

/// Current lock file schema version.
const LOCK_VERSION: i64 = 1;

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
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.is_file() {
            return Ok(Self::empty());
        }

        let source = std::fs::read_to_string(path)
            .map_err(|err| format!("cannot read `{}`: {err}", path.display()))?;
        Self::from_json(&source)
    }

    /// Save the lock file to disk.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let parent = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("cannot create `{}`: {err}", parent.display()))?;
        std::fs::write(path, self.to_json().into_bytes())
            .map_err(|err| format!("cannot write `{}`: {err}", path.display()))?;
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
    #[allow(clippy::too_many_arguments)]
    pub fn add_component(
        &mut self,
        name: &str,
        version: &str,
        source: &str,
        hash: &str,
        dependents: &[String],
        dependencies: &[String],
        revision: Option<&str>,
    ) {
        let key = Self::key(name, version);
        self.components.insert(
            key.clone(),
            LockEntry {
                name: name.to_string(),
                version: version.to_string(),
                source: source.to_string(),
                revision: revision.map(|s| s.to_string()),
                hash: hash.to_string(),
                dependents: dependents.to_vec(),
            },
        );
        self.graph
            .insert(key, dependencies.iter().map(|s| s.to_string()).collect());
    }

    /// Remove a component and any components that become orphaned.
    /// Returns the keys that were removed.
    #[allow(dead_code)]
    pub fn remove_component(&mut self, key: &str) -> Vec<String> {
        let mut removed = Vec::new();

        if self.components.remove(key).is_none() {
            return removed;
        }
        self.graph.remove(key);
        removed.push(key.to_string());

        loop {
            let orphan = self
                .components
                .iter()
                .find(|(k, entry)| {
                    !removed.contains(k) && entry.dependents.iter().all(|d| removed.contains(d))
                })
                .map(|(k, _)| k.clone());

            match orphan {
                Some(k) => {
                    self.components.remove(&k);
                    self.graph.remove(&k);
                    removed.push(k);
                }
                None => break,
            }
        }

        removed
    }

    /// Return all installed versions of a component name.
    #[allow(dead_code)]
    pub fn versions_of(&self, name: &str) -> Vec<&LockEntry> {
        self.components
            .values()
            .filter(|entry| entry.name == name)
            .collect()
    }

    fn from_json(source: &str) -> Result<Self, String> {
        let value = insular_core::json::decode(source).map_err(|err| err.to_string())?;
        let Value::Map(map) = value else {
            return Err("lock file must be a JSON object".to_string());
        };

        let version = match map.get("version") {
            Some(Value::Int(n)) => *n,
            Some(_) => return Err("lock `version` must be an integer".to_string()),
            None => return Err("lock file is missing `version`".to_string()),
        };

        if version != LOCK_VERSION {
            return Err(format!(
                "unsupported lock file version `{version}` (expected {LOCK_VERSION})"
            ));
        }

        let mut components = BTreeMap::new();
        match map.get("components") {
            Some(Value::Map(items)) => {
                for (key, value) in items {
                    let entry = parse_lock_entry(key, value)?;
                    components.insert(key.clone(), entry);
                }
            }
            Some(_) => return Err("lock `components` must be an object".to_string()),
            None => {}
        };

        let mut graph = BTreeMap::new();
        match map.get("graph") {
            Some(Value::Map(items)) => {
                for (key, value) in items {
                    let deps = match value {
                        Value::List(list) => list
                            .iter()
                            .map(|item| match item {
                                Value::Str(s) => Ok(s.to_string()),
                                _ => Err(format!("graph entry `{key}` must contain strings")),
                            })
                            .collect::<Result<Vec<_>, String>>()?,
                        _ => return Err(format!("graph entry `{key}` must be an array")),
                    };
                    graph.insert(key.clone(), deps);
                }
            }
            Some(_) => return Err("lock `graph` must be an object".to_string()),
            None => {}
        };

        Ok(Self { components, graph })
    }

    fn to_json(&self) -> String {
        let components = Value::Map(
            self.components
                .iter()
                .map(|(key, entry)| {
                    let mut map = BTreeMap::new();
                    map.insert("name".to_string(), Value::Str(entry.name.clone().into()));
                    map.insert(
                        "version".to_string(),
                        Value::Str(entry.version.clone().into()),
                    );
                    map.insert(
                        "source".to_string(),
                        Value::Str(entry.source.clone().into()),
                    );
                    if let Some(revision) = &entry.revision {
                        map.insert("revision".to_string(), Value::Str(revision.clone().into()));
                    }
                    map.insert("hash".to_string(), Value::Str(entry.hash.clone().into()));
                    map.insert(
                        "dependents".to_string(),
                        Value::List(
                            entry
                                .dependents
                                .iter()
                                .map(|d| Value::Str(d.clone().into()))
                                .collect(),
                        ),
                    );
                    (key.clone(), Value::Map(map))
                })
                .collect(),
        );

        let graph = Value::Map(
            self.graph
                .iter()
                .map(|(key, deps)| {
                    (
                        key.clone(),
                        Value::List(deps.iter().map(|d| Value::Str(d.clone().into())).collect()),
                    )
                })
                .collect(),
        );

        let mut root = BTreeMap::new();
        root.insert("version".to_string(), Value::Int(LOCK_VERSION));
        root.insert("components".to_string(), components);
        root.insert("graph".to_string(), graph);

        insular_core::json::encode(&Value::Map(root))
    }
}

fn parse_lock_entry(key: &str, value: &Value) -> Result<LockEntry, String> {
    let Value::Map(map) = value else {
        return Err(format!("lock entry `{key}` must be an object"));
    };

    let name = match map.get("name") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => return Err(format!("lock entry `{key}` `name` must be a string")),
        None => return Err(format!("lock entry `{key}` is missing `name`")),
    };

    let version = match map.get("version") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => return Err(format!("lock entry `{key}` `version` must be a string")),
        None => return Err(format!("lock entry `{key}` is missing `version`")),
    };

    let source = match map.get("source") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => return Err(format!("lock entry `{key}` `source` must be a string")),
        None => return Err(format!("lock entry `{key}` is missing `source`")),
    };

    let revision = match map.get("revision") {
        Some(Value::Str(s)) => Some(s.to_string()),
        Some(_) => return Err(format!("lock entry `{key}` `revision` must be a string")),
        None => None,
    };

    let hash = match map.get("hash") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => return Err(format!("lock entry `{key}` `hash` must be a string")),
        None => return Err(format!("lock entry `{key}` is missing `hash`")),
    };

    let dependents = match map.get("dependents") {
        Some(Value::List(list)) => list
            .iter()
            .map(|item| match item {
                Value::Str(s) => Ok(s.to_string()),
                _ => Err(format!(
                    "lock entry `{key}` `dependents` must contain strings"
                )),
            })
            .collect::<Result<Vec<_>, String>>()?,
        Some(_) => return Err(format!("lock entry `{key}` `dependents` must be an array")),
        None => Vec::new(),
    };

    Ok(LockEntry {
        name,
        version,
        source,
        revision,
        hash,
        dependents,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_empty_lock() {
        let lock = LockFile::empty();
        let json = lock.to_json();
        let parsed = LockFile::from_json(&json).unwrap();
        assert_eq!(lock, parsed);
    }

    #[test]
    fn round_trip_with_entries() {
        let mut lock = LockFile::empty();
        lock.add_component(
            "button",
            "1.0.0",
            "https://example.com/components/button",
            "sha256:abc",
            &["card@1.0.0".to_string()],
            &[],
            None,
        );
        lock.add_component(
            "card",
            "1.0.0",
            "https://example.com/components/card",
            "sha256:def",
            &[],
            &["button@1.0.0".to_string()],
            None,
        );

        let json = lock.to_json();
        let parsed = LockFile::from_json(&json).unwrap();
        assert_eq!(lock, parsed);
    }

    #[test]
    fn remove_component_cleans_orphans() {
        let mut lock = LockFile::empty();
        lock.add_component(
            "button",
            "1.0.0",
            "https://example.com/components/button",
            "sha256:abc",
            &["card@1.0.0".to_string()],
            &[],
            None,
        );
        lock.add_component(
            "icon",
            "1.0.0",
            "https://example.com/components/icon",
            "sha256:def",
            &["card@1.0.0".to_string()],
            &[],
            None,
        );
        lock.add_component(
            "card",
            "1.0.0",
            "https://example.com/components/card",
            "sha256:ghi",
            &[],
            &["button@1.0.0".to_string(), "icon@1.0.0".to_string()],
            None,
        );

        let removed = lock.remove_component("card@1.0.0");
        assert!(removed.contains(&"button@1.0.0".to_string()));
        assert!(removed.contains(&"icon@1.0.0".to_string()));
        assert!(!lock.components.contains_key("button@1.0.0"));
    }
}
