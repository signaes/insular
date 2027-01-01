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

    /// Several field findings collected in stable field order.
    Findings(Vec<ManifestError>),
}

impl ManifestError {
    fn from_findings(mut findings: Vec<ManifestError>) -> Self {
        if findings.len() == 1 {
            return findings.remove(0);
        }

        Self::Findings(findings)
    }
}

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidJson(err) => write!(f, "{err}"),
            Self::NotObject => write!(f, "manifest must be a JSON object"),
            Self::MissingField(field) => write!(f, "manifest is missing `{field}`"),
            Self::WrongType(field) => write!(f, "manifest `{field}` must be a string"),
            Self::Findings(findings) => {
                for (index, finding) in findings.iter().enumerate() {
                    if index > 0 {
                        f.write_str("; ")?;
                    }
                    write!(f, "{finding}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ManifestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::InvalidJson(err) => Some(err),
            Self::NotObject | Self::MissingField(_) | Self::WrongType(_) | Self::Findings(_) => {
                None
            }
        }
    }
}

fn required_string(
    map: &std::collections::BTreeMap<String, crate::Value>,
    field: &'static str,
    findings: &mut Vec<ManifestError>,
) -> Option<String> {
    match map.get(field) {
        Some(crate::Value::Str(value)) => Some(value.to_string()),
        Some(_) => {
            findings.push(ManifestError::WrongType(field));
            None
        }
        None => {
            findings.push(ManifestError::MissingField(field));
            None
        }
    }
}

pub(super) fn parse_manifest(source: &str) -> Result<(String, String), ManifestError> {
    let value = crate::json::decode(source).map_err(ManifestError::InvalidJson)?;

    let crate::Value::Map(map) = value else {
        return Err(ManifestError::NotObject);
    };

    let mut findings = Vec::new();
    let name = required_string(&map, "name", &mut findings);
    let version = required_string(&map, "version", &mut findings);

    match (name, version) {
        (Some(name), Some(version)) => Ok((name, version)),
        _ => Err(ManifestError::from_findings(findings)),
    }
}

pub(super) fn read_manifest(path: &Path) -> Result<(String, String), ManifestError> {
    let source = std::fs::read_to_string(path).map_err(ManifestError::Io)?;
    parse_manifest(&source)
}
