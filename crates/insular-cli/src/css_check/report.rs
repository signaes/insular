//! Diagnostic collection for the CSS static checks.

use serde::Serialize;

use super::source::CleanSource;

/// One CSS check failure with a source position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct CssDiagnostic {
    /// File path relative to the checked root.
    pub(super) path: String,
    /// 1-based source line.
    pub(super) line: usize,
    /// 1-based source column.
    pub(super) column: usize,
    /// Human-readable failure message.
    pub(super) message: String,
}

/// Collector for pass report lines and failure diagnostics.
#[derive(Default)]
pub(super) struct Report {
    /// Human-readable pass lines.
    pub(super) passes: Vec<String>,
    /// Failure diagnostics.
    pub(super) diagnostics: Vec<CssDiagnostic>,
}

impl Report {
    /// Create an empty report.
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Record a pass line.
    pub(super) fn pass(&mut self, message: String) {
        self.passes.push(message);
    }

    /// Record a failure at an explicit position.
    pub(super) fn fail(
        &mut self,
        path: &str,
        line: usize,
        column: usize,
        message: impl Into<String>,
    ) {
        self.diagnostics.push(CssDiagnostic {
            path: path.to_string(),
            line,
            column,
            message: message.into(),
        });
    }

    /// Record a failure at a byte index in cleaned source.
    pub(super) fn fail_clean(
        &mut self,
        path: &str,
        clean: &CleanSource,
        index: usize,
        message: impl Into<String>,
    ) {
        let (line, column) = clean.line_col(index);
        self.fail(path, line, column, message);
    }
}
