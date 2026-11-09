//! Errors that can occur while loading or rendering an email template.

use std::path::PathBuf;

/// Errors that can occur while loading or rendering an email template.
#[derive(Debug, Clone, PartialEq)]
pub enum EmailError {
    /// The template file could not be read.
    Read {
        /// Path that failed to read.
        path: PathBuf,
        /// Underlying error message.
        message: String,
    },

    /// The template could not be parsed or analyzed.
    Template {
        /// Underlying diagnostics from the analyzer.
        message: String,
    },

    /// The props JSON could not be decoded.
    Props {
        /// Underlying error message.
        message: String,
    },

    /// A requested resource is missing.
    NotFound {
        /// What kind of resource was missing.
        kind: &'static str,
        /// Name or path that was missing.
        name: String,
    },

    /// A built-in component could not be written to the temporary directory.
    Builtin {
        /// Underlying error message.
        message: String,
    },

    /// The rendered output could not be written.
    Write {
        /// Path that failed to write.
        path: PathBuf,
        /// Underlying error message.
        message: String,
    },
}

impl std::fmt::Display for EmailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EmailError::Read { path, message } => {
                write!(f, "cannot read `{}`: {message}", path.display())
            }
            EmailError::Template { message } => write!(f, "template error: {message}"),
            EmailError::Props { message } => write!(f, "props error: {message}"),
            EmailError::NotFound { kind, name } => write!(f, "{kind} `{name}` not found"),
            EmailError::Builtin { message } => write!(f, "built-in component error: {message}"),
            EmailError::Write { path, message } => {
                write!(f, "cannot write `{}`: {message}", path.display())
            }
        }
    }
}

impl std::error::Error for EmailError {}
