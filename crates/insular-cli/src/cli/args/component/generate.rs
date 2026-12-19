//! Arguments for `insular component generate`.

use std::path::PathBuf;

use clap::Args;

#[derive(Args)]
pub(crate) struct GenerateArgs {
    /// Name of the component. Used as the tag stem and file names.
    pub(crate) name: String,

    /// Directory to create the component in. Defaults to ./components.
    #[arg(short, long)]
    pub(crate) dir: Option<PathBuf>,

    /// Create a flat component instead of a directory component.
    #[arg(long)]
    pub(crate) flat: bool,

    /// Do not create a JavaScript file.
    #[arg(long)]
    pub(crate) no_js: bool,

    /// Do not create a CSS file.
    #[arg(long)]
    pub(crate) no_css: bool,

    /// Create an island component with a minimal JS module.
    #[arg(long)]
    pub(crate) island: bool,

    /// Create a TypeScript file instead of JavaScript.
    #[arg(long)]
    pub(crate) ts: bool,

    /// Describe the scaffold without writing any files.
    #[arg(long)]
    pub(crate) dry_run: bool,
}
