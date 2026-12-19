//! Site error type.

use insular_core::{Diagnostic, TemplateError};

use crate::site::props::PropError;

/// Errors that can occur while loading, checking, or building a site.
#[derive(Debug, Clone, PartialEq)]
pub enum SiteError {
    /// Configuration error.
    Config(crate::site::config::ConfigError),

    /// Site indexing error.
    Index(crate::site::index::IndexError),

    /// Page prop preparation error.
    Props(PropError),

    /// Template parse or analysis error.
    Template(TemplateError),

    /// One or more diagnostics from site-level checks.
    Diagnostics(Vec<Diagnostic>),

    /// I/O error.
    Io(String),
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SiteError::Config(err) => write!(f, "{err}"),
            SiteError::Index(err) => write!(f, "{err}"),
            SiteError::Props(err) => write!(f, "{err}"),
            SiteError::Template(err) => write!(f, "{err}"),
            SiteError::Diagnostics(diagnostics) => {
                let text: String = diagnostics
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{}:{}:{}: {}\n",
                            diagnostic.path.display(),
                            diagnostic.line,
                            diagnostic.column,
                            diagnostic.message
                        )
                    })
                    .collect();
                f.write_str(&text)
            }
            SiteError::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for SiteError {}

impl From<crate::site::config::ConfigError> for SiteError {
    fn from(err: crate::site::config::ConfigError) -> Self {
        SiteError::Config(err)
    }
}

impl From<crate::site::index::IndexError> for SiteError {
    fn from(err: crate::site::index::IndexError) -> Self {
        SiteError::Index(err)
    }
}

impl From<PropError> for SiteError {
    fn from(err: PropError) -> Self {
        SiteError::Props(err)
    }
}

impl From<TemplateError> for SiteError {
    fn from(err: TemplateError) -> Self {
        SiteError::Template(err)
    }
}
