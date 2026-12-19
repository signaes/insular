//! Arguments for `insular component clone`.

use std::path::PathBuf;

use clap::Args;

#[derive(Args)]
pub(crate) struct CloneArgs {
    /// URL, local path, or git URL to the component.
    pub(crate) source: String,

    /// Directory to clone the component into. Defaults to ./components.
    #[arg(short, long)]
    pub(crate) dir: Option<PathBuf>,

    /// Local name for the cloned component.
    #[arg(short, long)]
    pub(crate) as_name: Option<String>,

    /// Path inside the git repository that contains the component.
    #[arg(long)]
    pub(crate) path: Option<String>,

    /// Git tag to clone.
    #[arg(long, group = "git_ref")]
    pub(crate) tag: Option<String>,

    /// Git branch to clone.
    #[arg(long, group = "git_ref")]
    pub(crate) branch: Option<String>,

    /// Git revision (commit SHA) to clone.
    #[arg(long, group = "git_ref")]
    pub(crate) rev: Option<String>,

    /// Describe the clone without writing any files.
    #[arg(long)]
    pub(crate) dry_run: bool,
}
