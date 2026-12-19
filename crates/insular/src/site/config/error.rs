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
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<JsonError> for ConfigError {
    fn from(err: JsonError) -> Self {
        ConfigError::Json(err)
    }
}
