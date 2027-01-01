//! Build options and report.

use std::path::PathBuf;

/// Options controlling a site build.
pub struct BuildOptions {
    /// Output directory override, relative to the site root.
    pub out: Option<PathBuf>,

    /// Whether to clean the output directory before writing.
    pub clean: bool,

    /// When `true`, no files are written and the build report is returned as
    /// if the build had succeeded.
    pub dry_run: bool,

    /// The user's home directory, supplied by the caller so output validation
    /// stays pure. `None` disables the home-directory guard.
    pub home: Option<PathBuf>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            out: None,
            clean: true,
            dry_run: false,
            home: None,
        }
    }
}

/// Report produced by a successful build.
#[derive(Debug)]
pub struct BuildReport {
    /// Number of pages written.
    pub pages: usize,

    /// Number of static assets copied.
    pub assets: usize,

    /// Number of distinct islands emitted.
    pub islands: usize,

    /// Absolute output directory.
    pub out: PathBuf,
}
