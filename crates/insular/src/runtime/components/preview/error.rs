use std::path::PathBuf;

use insular_core::JsonError;

/// An error produced while loading a component preview JSON file.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewError {
    /// The preview file could not be read.
    Io {
        /// Path to the preview file.
        path: PathBuf,

        /// Underlying I/O error text.
        message: String,
    },

    /// The preview file is not valid JSON.
    Json {
        /// Path to the preview file.
        path: PathBuf,

        /// JSON parser error.
        error: JsonError,
    },

    /// The preview JSON root value is not an object.
    NotAnObject {
        /// Path to the preview file.
        path: PathBuf,
    },
}

impl std::fmt::Display for PreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PreviewError::Io { path, message } => {
                write!(
                    f,
                    "cannot read preview props `{}`: {message}",
                    path.display()
                )
            }
            PreviewError::Json { path, error } => {
                write!(f, "invalid preview JSON `{}`: {error}", path.display())
            }
            PreviewError::NotAnObject { path } => {
                write!(
                    f,
                    "preview props `{}` must be a JSON object",
                    path.display()
                )
            }
        }
    }
}

impl std::error::Error for PreviewError {}
