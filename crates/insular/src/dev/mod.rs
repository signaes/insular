//! Build-and-watch loop for development tooling and embedders.
//!
//! [`watch`] performs an initial site build, watches the site sources, and
//! rebuilds on changes. It yields [`BuildEvent`] outcomes over an in-process
//! channel and never serves HTTP or prints to stdout, so a framework can embed
//! the loop next to its own dev server. The `insular dev` command is a thin
//! wrapper over this module.
//!
//! The watched paths, ignore rules, and debounce window live here in one
//! place. Drop the returned [`DevWatch`] or call [`DevWatch::shutdown`] to stop
//! the watcher task.
//!
//! ```no_run
//! use std::path::Path;
//! use insular::dev::{BuildEvent, DevOptions, DevWatch, DevError};
//!
//! async fn run(root: &Path) -> Result<(), DevError> {
//!     let mut watch: DevWatch = insular::dev::watch(root, DevOptions::default()).await?;
//!     println!("built {} page(s)", watch.initial_report().pages);
//!
//!     while let Some(event) = watch.recv().await {
//!         match event {
//!             BuildEvent::Built(report) => println!("rebuilt {}", report.pages),
//!             BuildEvent::Failed(failure) => eprintln!("{failure}"),
//!         }
//!     }
//!
//!     Ok(())
//! }
//! ```

mod build;
mod decision;
mod watch;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

pub use build::{BuildEvent, BuildFailure};
pub use decision::{ChangeKind, should_rebuild};
pub use watch::{DevWatch, watch};

/// Options for [`watch`].
#[derive(Debug, Clone)]
pub struct DevOptions {
    /// Output directory relative to the site root, or an absolute path inside
    /// it. Defaults to `dist`.
    pub out: PathBuf,

    /// Minimum interval between rebuilds triggered by filesystem events.
    pub debounce: Duration,

    /// The user's home directory, passed through to output validation so the
    /// build stays free of environment lookups. `None` disables the
    /// home-directory guard.
    pub home: Option<PathBuf>,
}

impl Default for DevOptions {
    fn default() -> Self {
        Self {
            out: PathBuf::from("dist"),
            debounce: watch::DEFAULT_DEBOUNCE,
            home: None,
        }
    }
}

/// Error starting the dev watch loop.
#[derive(Debug)]
pub enum DevError {
    /// The initial build failed.
    Build(BuildFailure),

    /// The filesystem watcher could not be started or could not watch a path.
    Watcher(String),
}

impl fmt::Display for DevError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(failure) => write!(f, "{failure}"),
            Self::Watcher(message) => write!(f, "cannot start file watcher: {message}"),
        }
    }
}

impl std::error::Error for DevError {}
