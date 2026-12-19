//! Arguments for `insular component package`.

use std::path::PathBuf;

use clap::Args;

#[derive(Args)]
pub(crate) struct PackageArgs {
    /// Component directory. Defaults to the current directory.
    pub(crate) dir: Option<PathBuf>,

    /// Bump the component version before packaging.
    /// If no value is given, prompts for the new version.
    #[arg(long, value_name = "VERSION")]
    pub(crate) bump: Option<Option<String>>,

    /// Describe the package without writing any files.
    #[arg(long)]
    pub(crate) dry_run: bool,
}
