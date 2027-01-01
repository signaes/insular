//! `insular email` subcommand arguments.

use std::path::PathBuf;

use clap::Subcommand;

#[derive(Subcommand)]
pub(crate) enum EmailCommand {
    /// Render an email template to HTML.
    Render {
        /// Path to the `.html` or `.tsx` email template.
        file: PathBuf,

        /// JSON props object to pass to the template.
        #[arg(short, long)]
        props: Option<String>,

        /// Output file. Prints to stdout when omitted.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },

    /// Print TypeScript declarations for TSX email authoring.
    Types {
        /// Output file. Prints to stdout when omitted.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}
