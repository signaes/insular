//! Diagnostic and error types shared by the parser, analyzer, and site layers.

use std::path::PathBuf;

/// A single diagnostic message with a source location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Path to the file where the diagnostic originated.
    pub path: PathBuf,

    /// One-based line number.
    pub line: usize,

    /// One-based column number, counting characters.
    pub column: usize,

    /// Human-readable message.
    pub message: String,
}

impl Diagnostic {
    /// Create a new diagnostic.
    pub fn new(
        path: impl Into<PathBuf>,
        line: usize,
        column: usize,
        message: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            line,
            column,
            message: message.into(),
        }
    }
}

/// A non-empty collection of diagnostics produced by template analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateError {
    /// Diagnostics that describe why the template could not be analyzed.
    pub diagnostics: Vec<Diagnostic>,
}

impl TemplateError {
    /// Create a new template error from a single diagnostic.
    pub fn new(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostics: vec![diagnostic],
        }
    }
}

impl std::fmt::Display for TemplateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for diagnostic in &self.diagnostics {
            write!(
                f,
                "{}:{}:{}: {}",
                diagnostic.path.display(),
                diagnostic.line,
                diagnostic.column,
                diagnostic.message
            )?;
        }

        Ok(())
    }
}

impl std::error::Error for TemplateError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn diagnostic_display() {
        let diagnostic = Diagnostic::new("pages/about.html", 3, 5, "unknown prop");
        assert_eq!(diagnostic.path, PathBuf::from("pages/about.html"));
        assert_eq!(diagnostic.line, 3);
        assert_eq!(diagnostic.column, 5);
        assert_eq!(diagnostic.message, "unknown prop");
    }

    #[test]
    fn template_error_display() {
        let error = TemplateError::new(Diagnostic::new("x.html", 1, 1, "boom"));
        let text = error.to_string();
        assert!(text.contains("x.html:1:1: boom"));
    }
}
