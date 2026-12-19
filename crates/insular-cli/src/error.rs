//! Typed errors for the `insular` CLI.
//!
//! Domain functions return [`CliError`] instead of a bare `String` so the
//! caller keeps the underlying source while the user-facing message stays
//! unchanged.

use std::fmt;
use std::path::Path;

use insular::SiteError;
use insular::site::config::ConfigError;
use insular_core::json::JsonError;

/// An error produced by a CLI command.
#[derive(Debug)]
pub(crate) enum CliError {
    /// A validation or domain error with no underlying source.
    Message(String),

    /// An I/O failure with optional context naming the failed operation.
    Io {
        /// User-facing description of what failed.
        context: Option<String>,

        /// Underlying I/O error.
        source: std::io::Error,
    },

    /// A JSON decoding failure with optional context.
    Json {
        /// User-facing description of what failed.
        context: Option<String>,

        /// Underlying JSON error.
        source: JsonError,
    },

    /// Any other failure with optional context and a preserved source.
    Source {
        /// User-facing description of what failed.
        context: Option<String>,

        /// Underlying error.
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

impl CliError {
    /// Create an error from a user-facing message.
    pub(crate) fn message(message: impl Into<String>) -> Self {
        Self::Message(message.into())
    }

    /// Create an I/O error with context naming the failed operation.
    pub(crate) fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: Some(context.into()),
            source,
        }
    }

    /// Create an I/O error for a failed read of `path`.
    pub(crate) fn read(path: &Path, source: std::io::Error) -> Self {
        Self::io(format!("cannot read `{}`", path.display()), source)
    }

    /// Create an I/O error for a failed write to `path`.
    pub(crate) fn write(path: &Path, source: std::io::Error) -> Self {
        Self::io(format!("cannot write `{}`", path.display()), source)
    }

    /// Create an I/O error for a failed directory creation at `path`.
    pub(crate) fn create(path: &Path, source: std::io::Error) -> Self {
        Self::io(format!("cannot create `{}`", path.display()), source)
    }

    /// Create an error that keeps an arbitrary underlying source.
    pub(crate) fn with_source(
        context: impl Into<String>,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self::Source {
            context: Some(context.into()),
            source: Box::new(source),
        }
    }
}

fn write_with_context(
    f: &mut fmt::Formatter<'_>,
    context: Option<&str>,
    source: &dyn fmt::Display,
) -> fmt::Result {
    match context {
        Some(context) => write!(f, "{context}: {source}"),
        None => write!(f, "{source}"),
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) => f.write_str(message),
            Self::Io { context, source } => write_with_context(f, context.as_deref(), source),
            Self::Json { context, source } => write_with_context(f, context.as_deref(), source),
            Self::Source { context, source } => {
                write_with_context(f, context.as_deref(), source.as_ref())
            }
        }
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Message(_) => None,
            Self::Io { source, .. } => Some(source),
            Self::Json { source, .. } => Some(source),
            Self::Source { source, .. } => Some(source.as_ref()),
        }
    }
}

impl From<JsonError> for CliError {
    fn from(source: JsonError) -> Self {
        Self::Json {
            context: None,
            source,
        }
    }
}

impl From<std::io::Error> for CliError {
    fn from(source: std::io::Error) -> Self {
        Self::Io {
            context: None,
            source,
        }
    }
}

impl From<ConfigError> for CliError {
    fn from(source: ConfigError) -> Self {
        Self::Source {
            context: None,
            source: Box::new(source),
        }
    }
}

impl From<SiteError> for CliError {
    fn from(source: SiteError) -> Self {
        Self::Source {
            context: None,
            source: Box::new(source),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn message_displays_verbatim_without_source() {
        let err = CliError::message("boom");
        assert_eq!(err.to_string(), "boom");
        assert!(std::error::Error::source(&err).is_none());
    }

    #[test]
    fn io_error_displays_context_and_keeps_source() {
        let source = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
        let err = CliError::io("cannot read `file`", source);
        assert_eq!(err.to_string(), "cannot read `file`: missing");
        assert!(std::error::Error::source(&err).is_some());
    }

    #[test]
    fn json_error_keeps_source_without_context() {
        let source = insular_core::json::decode("{").unwrap_err();
        let expected = source.to_string();
        let err = CliError::from(source);
        assert_eq!(err.to_string(), expected);
        assert!(std::error::Error::source(&err).is_some());
    }

    #[test]
    fn with_source_displays_context_and_keeps_source() {
        let source = std::io::Error::other("inner");
        let err = CliError::with_source("outer", source);
        assert_eq!(err.to_string(), "outer: inner");
        assert!(std::error::Error::source(&err).is_some());
    }

    #[test]
    fn read_write_create_add_context() {
        let io = || std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
        let read = CliError::read(Path::new("a.txt"), io());
        let write = CliError::write(Path::new("b.txt"), io());
        let create = CliError::create(Path::new("c"), io());
        assert_eq!(read.to_string(), "cannot read `a.txt`: missing");
        assert_eq!(write.to_string(), "cannot write `b.txt`: missing");
        assert_eq!(create.to_string(), "cannot create `c`: missing");
        assert!(std::error::Error::source(&read).is_some());
    }

    #[test]
    fn conversions_display_without_context() {
        let config = CliError::from(ConfigError::NotAnObject);
        assert_eq!(config.to_string(), "config must be a JSON object");
        assert!(std::error::Error::source(&config).is_some());

        let site = CliError::from(SiteError::Io("disk".to_string()));
        assert_eq!(site.to_string(), "I/O error: disk");
        assert!(std::error::Error::source(&site).is_some());
    }

    #[test]
    fn variant_contexts_display_verbatim_when_none() {
        let converted = CliError::from(std::io::Error::other("converted"));
        assert_eq!(converted.to_string(), "converted");
        assert!(std::error::Error::source(&converted).is_some());

        let io = CliError::Io {
            context: None,
            source: std::io::Error::other("io"),
        };
        assert_eq!(io.to_string(), "io");
        assert!(std::error::Error::source(&io).is_some());

        let json = CliError::Json {
            context: None,
            source: insular_core::json::decode("{").unwrap_err(),
        };
        assert!(!json.to_string().is_empty());
        assert!(std::error::Error::source(&json).is_some());

        let json_ctx = CliError::Json {
            context: Some("bad json".to_string()),
            source: insular_core::json::decode("{").unwrap_err(),
        };
        assert!(json_ctx.to_string().starts_with("bad json: "));

        let source = CliError::Source {
            context: None,
            source: Box::new(std::io::Error::other("inner")),
        };
        assert_eq!(source.to_string(), "inner");
        assert!(std::error::Error::source(&source).is_some());
    }
}
