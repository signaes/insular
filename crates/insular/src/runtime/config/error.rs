use super::*;

/// An error produced while loading site configuration.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    /// The config file could not be read.
    Io(String),

    /// JSON parsing failed.
    Json(JsonError),

    /// The top-level JSON value is not an object.
    NotAnObject,

    /// An unknown top-level key was found.
    UnknownKey(String),

    /// A field has an invalid value.
    InvalidValue {
        /// Field name.
        field: String,

        /// Human-readable explanation.
        message: String,
    },

    /// Several validation findings collected in deterministic key order.
    Findings(Vec<ConfigError>),
}

impl ConfigError {
    /// Combine validation findings into one error.
    ///
    /// A single finding keeps its own variant; two or more findings are
    /// returned as [`ConfigError::Findings`] in the order given.
    pub(super) fn from_findings(mut findings: Vec<ConfigError>) -> Self {
        if findings.len() == 1 {
            return findings.remove(0);
        }

        ConfigError::Findings(findings)
    }

    /// Every validation finding carried by this error, in stable order.
    ///
    /// A single error returns a slice containing itself.
    pub fn findings(&self) -> &[ConfigError] {
        match self {
            ConfigError::Findings(findings) => findings,
            other => std::slice::from_ref(other),
        }
    }
}

pub(super) fn invalid(field: impl Into<String>, message: impl Into<String>) -> ConfigError {
    ConfigError::InvalidValue {
        field: field.into(),
        message: message.into(),
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Io(msg) => write!(f, "cannot read config: {msg}"),
            ConfigError::Json(err) => write!(f, "config JSON error: {err}"),
            ConfigError::NotAnObject => write!(f, "config must be a JSON object"),
            ConfigError::UnknownKey(key) => write!(f, "unknown config key `{key}`"),
            ConfigError::InvalidValue { field, message } => {
                write!(f, "invalid value for `{field}`: {message}")
            }
            ConfigError::Findings(findings) => {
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

impl std::error::Error for ConfigError {}

impl From<JsonError> for ConfigError {
    fn from(err: JsonError) -> Self {
        ConfigError::Json(err)
    }
}
