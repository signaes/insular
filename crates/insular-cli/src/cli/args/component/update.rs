//! Arguments for `insular component update`.

use std::path::PathBuf;

use clap::Args;

#[derive(Args)]
pub(crate) struct UpdateArgs {
    /// Component path to update. Omit with `--all` to update every added component.
    pub(crate) path: Option<PathBuf>,

    /// Pin to a specific version instead of using the remote default.
    #[arg(short, long)]
    pub(crate) version: Option<String>,

    /// Change the tracked git tag.
    #[arg(long, group = "git_ref")]
    pub(crate) tag: Option<String>,

    /// Change the tracked git branch.
    #[arg(long, group = "git_ref")]
    pub(crate) branch: Option<String>,

    /// Change the tracked git revision.
    #[arg(long, group = "git_ref")]
    pub(crate) rev: Option<String>,

    /// Update all added components.
    #[arg(long)]
    pub(crate) all: bool,

    /// Overwrite a version whose local hash differs from the remote.
    #[arg(long)]
    pub(crate) force: bool,

    /// Skip the confirmation prompt.
    #[arg(short, long)]
    pub(crate) yes: bool,

    /// Describe the update without writing any files.
    #[arg(long)]
    pub(crate) dry_run: bool,

    /// Directory containing components. Defaults to ./components.
    #[arg(short, long)]
    pub(crate) dir: Option<PathBuf>,
}
