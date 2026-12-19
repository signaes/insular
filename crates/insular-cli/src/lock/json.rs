//! JSON encoding and decoding for the lock file.

use std::collections::BTreeMap;

use insular_core::Value;

use crate::error::CliError;

use super::entry::parse_lock_entry;
use super::{LOCK_VERSION, LockFile};

impl LockFile {
    pub(super) fn from_json(source: &str) -> Result<Self, CliError> {
        let value = insular_core::json::decode(source)?;
        let Value::Map(map) = value else {
            return Err(CliError::message("lock file must be a JSON object"));
        };

        let version = match map.get("version") {
            Some(Value::Int(n)) => *n,
            Some(_) => return Err(CliError::message("lock `version` must be an integer")),
            None => return Err(CliError::message("lock file is missing `version`")),
        };

        if version != LOCK_VERSION {
            return Err(CliError::message(format!(
                "unsupported lock file version `{version}` (expected {LOCK_VERSION})"
            )));
        }

        let mut components = BTreeMap::new();

        match map.get("components") {
            Some(Value::Map(items)) => {
                for (key, value) in items {
                    let entry = parse_lock_entry(key, value)?;
                    components.insert(key.clone(), entry);
                }
            }
            Some(_) => return Err(CliError::message("lock `components` must be an object")),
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
                                _ => Err(CliError::message(format!(
                                    "graph entry `{key}` must contain strings"
                                ))),
                            })
                            .collect::<Result<Vec<_>, CliError>>()?,
                        _ => {
                            return Err(CliError::message(format!(
                                "graph entry `{key}` must be an array"
                            )));
                        }
                    };
                    graph.insert(key.clone(), deps);
                }
            }
            Some(_) => return Err(CliError::message("lock `graph` must be an object")),
            None => {}
        };

        Ok(Self { components, graph })
    }

    pub(super) fn to_json(&self) -> String {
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
