//! Arguments for `insular component downgrade`.

use std::path::PathBuf;

use clap::Args;

#[derive(Args)]
pub(crate) struct DowngradeArgs {
    /// Component path to downgrade.
    pub(crate) path: PathBuf,

    /// Version to downgrade to. Required.
    #[arg(short, long)]
    pub(crate) version: String,

    /// Change the tracked git tag.
    #[arg(long, group = "git_ref")]
    pub(crate) tag: Option<String>,

    /// Change the tracked git branch.
    #[arg(long, group = "git_ref")]
    pub(crate) branch: Option<String>,

    /// Change the tracked git revision.
    #[arg(long, group = "git_ref")]
    pub(crate) rev: Option<String>,

    /// Overwrite a version whose local hash differs from the remote.
    #[arg(long)]
    pub(crate) force: bool,

    /// Skip the confirmation prompt.
    #[arg(short, long)]
    pub(crate) yes: bool,

    /// Describe the downgrade without writing any files.
    #[arg(long)]
    pub(crate) dry_run: bool,

    /// Directory containing components. Defaults to ./components.
    #[arg(short, long)]
    pub(crate) dir: Option<PathBuf>,
}
