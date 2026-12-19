//! Reading and validating versioned component manifests.

use std::path::Path;

/// Error returned when a component manifest cannot be read or parsed.
#[derive(Debug)]
pub(super) enum ManifestError {
    /// The manifest file could not be read.
    Io(std::io::Error),

    /// The manifest was not valid JSON.
    InvalidJson(crate::JsonError),

    /// The manifest's top-level JSON value was not an object.
    NotObject,

    /// A required field was absent.
    MissingField(&'static str),

    /// A required field had the wrong JSON type.
    WrongType(&'static str),
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidJson(err) => write!(f, "{err}"),
            Self::NotObject => write!(f, "manifest must be a JSON object"),
            Self::MissingField(field) => write!(f, "manifest is missing `{field}`"),
            Self::WrongType(field) => write!(f, "manifest `{field}` must be a string"),
        }
    }
}

impl std::error::Error for ManifestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::InvalidJson(err) => Some(err),
            Self::NotObject | Self::MissingField(_) | Self::WrongType(_) => None,
        }
    }
}

pub(super) fn read_manifest(path: &Path) -> Result<(String, String), ManifestError> {
    let source = std::fs::read_to_string(path).map_err(ManifestError::Io)?;
    let value = crate::json::decode(&source).map_err(ManifestError::InvalidJson)?;

    let crate::Value::Map(map) = value else {
        return Err(ManifestError::NotObject);
    };

    let name = match map.get("name") {
        Some(crate::Value::Str(s)) => s.to_string(),
        Some(_) => return Err(ManifestError::WrongType("name")),
        None => return Err(ManifestError::MissingField("name")),
    };

    let version = match map.get("version") {
        Some(crate::Value::Str(s)) => s.to_string(),
        Some(_) => return Err(ManifestError::WrongType("version")),
        None => return Err(ManifestError::MissingField("version")),
    };

    Ok((name, version))
}
