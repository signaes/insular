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

    /// TSX email validation or lowering reported located diagnostics.
    Diagnostics {
        /// One formatted `path:line:column: message` entry per finding.
        messages: Vec<String>,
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
            EmailError::Diagnostics { messages } => {
                write!(f, "email TSX error: {}", messages.join("; "))
            }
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn display_formats_each_variant() {
        let cases: Vec<(EmailError, &str)> = vec![
            (
                EmailError::Read {
                    path: PathBuf::from("a.html"),
                    message: "missing".to_string(),
                },
                "cannot read `a.html`: missing",
            ),
            (
                EmailError::Template {
                    message: "bad tag".to_string(),
                },
                "template error: bad tag",
            ),
            (
                EmailError::Diagnostics {
                    messages: vec![
                        "a.tsx:1:2: first".to_string(),
                        "a.tsx:3:4: second".to_string(),
                    ],
                },
                "email TSX error: a.tsx:1:2: first; a.tsx:3:4: second",
            ),
            (
                EmailError::Props {
                    message: "bad json".to_string(),
                },
                "props error: bad json",
            ),
            (
                EmailError::NotFound {
                    kind: "component",
                    name: "card".to_string(),
                },
                "component `card` not found",
            ),
            (
                EmailError::Builtin {
                    message: "cannot write".to_string(),
                },
                "built-in component error: cannot write",
            ),
            (
                EmailError::Write {
                    path: PathBuf::from("out.html"),
                    message: "denied".to_string(),
                },
                "cannot write `out.html`: denied",
            ),
        ];

        for (error, expected) in cases {
            assert_eq!(error.to_string(), expected);
        }
    }
}
