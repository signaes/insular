use super::*;

/// Reserved prop names that cannot come from data or sidecars.
pub const RESERVED_PROPS: &[&str] = &["site", "page", "collections"];

/// Errors that can occur while preparing page props.
#[derive(Debug, Clone, PartialEq)]
pub enum PropError {
    /// A JSON file could not be parsed.
    Json(JsonError),

    /// A sidecar is not a JSON object.
    NotAnObject {
        /// Root-relative path to the offending file.
        path: String,
    },

    /// A reserved prop name was used.
    ReservedName {
        /// Root-relative path to the offending file.
        path: String,

        /// The reserved name.
        name: String,
    },
}

impl std::fmt::Display for PropError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PropError::Json(err) => write!(f, "JSON error: {err}"),
            PropError::NotAnObject { path } => write!(f, "`{path}` must be a JSON object"),
            PropError::ReservedName { path, name } => {
                write!(f, "`{path}` uses reserved prop name `{name}`")
            }
        }
    }
}

impl std::error::Error for PropError {}

impl From<JsonError> for PropError {
    fn from(err: JsonError) -> Self {
        PropError::Json(err)
    }
}
