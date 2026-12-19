//! Parsing a single lock file component entry.

use insular_core::Value;

use crate::error::CliError;

use super::LockEntry;

pub(super) fn parse_lock_entry(key: &str, value: &Value) -> Result<LockEntry, CliError> {
    let Value::Map(map) = value else {
        return Err(CliError::message(format!(
            "lock entry `{key}` must be an object"
        )));
    };

    let name = match map.get("name") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => {
            return Err(CliError::message(format!(
                "lock entry `{key}` `name` must be a string"
            )));
        }
        None => {
            return Err(CliError::message(format!(
                "lock entry `{key}` is missing `name`"
            )));
        }
    };

    let version = match map.get("version") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => {
            return Err(CliError::message(format!(
                "lock entry `{key}` `version` must be a string"
            )));
        }
        None => {
            return Err(CliError::message(format!(
                "lock entry `{key}` is missing `version`"
            )));
        }
    };

    let source = match map.get("source") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => {
            return Err(CliError::message(format!(
                "lock entry `{key}` `source` must be a string"
            )));
        }
        None => {
            return Err(CliError::message(format!(
                "lock entry `{key}` is missing `source`"
            )));
        }
    };

    let revision = match map.get("revision") {
        Some(Value::Str(s)) => Some(s.to_string()),
        Some(_) => {
            return Err(CliError::message(format!(
                "lock entry `{key}` `revision` must be a string"
            )));
        }
        None => None,
    };

    let hash = match map.get("hash") {
        Some(Value::Str(s)) => s.to_string(),
        Some(_) => {
            return Err(CliError::message(format!(
                "lock entry `{key}` `hash` must be a string"
            )));
        }
        None => {
            return Err(CliError::message(format!(
                "lock entry `{key}` is missing `hash`"
            )));
        }
    };

    let dependents = match map.get("dependents") {
        Some(Value::List(list)) => list
            .iter()
            .map(|item| match item {
                Value::Str(s) => Ok(s.to_string()),
                _ => Err(CliError::message(format!(
                    "lock entry `{key}` `dependents` must contain strings"
                ))),
            })
            .collect::<Result<Vec<_>, CliError>>()?,
        Some(_) => {
            return Err(CliError::message(format!(
                "lock entry `{key}` `dependents` must be an array"
            )));
        }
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
