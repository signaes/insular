//! Site build and outcome types for the dev loop.

use std::fmt;
use std::path::Path;

use insular_core::Diagnostic;

use crate::site::{BuildOptions, BuildReport, Site, SiteError};

/// Outcome of a dev build.
#[derive(Debug)]
pub enum BuildEvent {
    /// A build completed successfully.
    Built(BuildReport),

    /// A build failed.
    Failed(BuildFailure),
}

/// A failed dev build.
#[derive(Debug)]
pub struct BuildFailure {
    error: SiteError,
}

impl BuildFailure {
    pub(super) fn from_error(error: SiteError) -> Self {
        Self { error }
    }

    /// The underlying site error.
    pub fn error(&self) -> &SiteError {
        &self.error
    }

    /// Structured diagnostics carried by the error, when it has any.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        match &self.error {
            SiteError::Diagnostics(diagnostics) => diagnostics,
            SiteError::Template(template) => &template.diagnostics,
            _ => &[],
        }
    }
}

impl fmt::Display for BuildFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.error {
            SiteError::Diagnostics(diagnostics) => {
                let text = diagnostics
                    .iter()
                    .map(format_diagnostic)
                    .collect::<Vec<_>>()
                    .join("\n");
                f.write_str(&text)
            }
            error => write!(f, "{error}"),
        }
    }
}

fn format_diagnostic(diagnostic: &Diagnostic) -> String {
    format!(
        "{}:{}:{}: {}",
        diagnostic.path.display(),
        diagnostic.line,
        diagnostic.column,
        diagnostic.message
    )
}

pub(super) fn build_site(
    root: &Path,
    out: &Path,
    home: Option<&Path>,
) -> Result<BuildReport, BuildFailure> {
    let site = Site::load(root).map_err(BuildFailure::from_error)?;
    let options = BuildOptions {
        out: Some(out.strip_prefix(root).unwrap_or(out).to_path_buf()),
        clean: true,
        dry_run: false,
        home: home.map(Path::to_path_buf),
    };

    site.build(&options).map_err(BuildFailure::from_error)
}
