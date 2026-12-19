//! `insular convert` subcommand arguments.

use std::path::PathBuf;

use clap::Subcommand;

use crate::convert_cmd::ColorSpace;

#[derive(Subcommand)]
pub(crate) enum ConvertCommand {
    /// Convert color values to another color space.
    Colors {
        /// Target color space.
        #[arg(long, value_enum, default_value = "oklch")]
        to: ColorSpace,

        /// Write changes in place instead of previewing them.
        #[arg(short, long)]
        write: bool,

        /// Files or directories to process.
        paths: Vec<PathBuf>,
    },
}
