//! CLI entry point for the `insular` static-site generator.
//!
//! This crate is the only `insular` crate that takes third-party dependencies.
//! The heavier server dependencies (`axum`, `tokio`, `notify`, …) are optional
//! and only enabled by the `server` feature, which powers the `dev` and
//! `gallery` subcommands.

#![deny(missing_docs)]

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

mod build_cmd;
mod check;
#[cfg(feature = "server")]
mod dev;
mod diagnostic;
#[cfg(feature = "server")]
mod gallery;
mod new;
mod test_cmd;

/// The `insular` static-site generator.
#[derive(Parser)]
#[command(name = "insular", version, about = "HTML components and static sites")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new site scaffold.
    New {
        /// Directory to create.
        dir: PathBuf,
    },

    /// Check a site or component tree for problems.
    Check {
        /// Directory to check. Defaults to the current directory.
        dir: Option<PathBuf>,
    },

    /// Run snapshot tests for components.
    Test {
        /// Directory containing components. Defaults to ./components or the current directory.
        components_dir: Option<PathBuf>,

        /// Update snapshots to match current output.
        #[arg(short, long)]
        update: bool,
    },

    /// Build a static site.
    Build {
        /// Directory to build. Defaults to the current directory.
        dir: Option<PathBuf>,

        /// Output directory override, relative to the site root.
        #[arg(long)]
        out: Option<PathBuf>,

        /// Do not clean the output directory before writing.
        #[arg(long)]
        no_clean: bool,
    },

    /// Build, serve, and watch for changes.
    #[cfg(feature = "server")]
    Dev {
        /// Directory to serve. Defaults to the current directory.
        dir: Option<PathBuf>,

        /// Port to listen on.
        #[arg(long, default_value_t = 4000)]
        port: u16,

        /// Open the site in a browser.
        #[arg(long)]
        open: bool,
    },

    /// Serve a component gallery.
    #[cfg(feature = "server")]
    Gallery {
        /// Directory containing components. Defaults to ./components or the current directory.
        components_dir: Option<PathBuf>,

        /// Port to listen on.
        #[arg(long, default_value_t = 4002)]
        port: u16,

        /// Open the gallery in a browser.
        #[arg(long)]
        open: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Command::New { dir } => new::run(&dir),
        Command::Check { dir } => {
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            check::run(&dir)
        }
        Command::Test {
            components_dir,
            update,
        } => {
            let dir = components_dir.unwrap_or_else(|| {
                if PathBuf::from("components").is_dir() {
                    PathBuf::from("components")
                } else {
                    PathBuf::from(".")
                }
            });
            test_cmd::run(&dir, update)
        }
        Command::Build { dir, out, no_clean } => {
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            build_cmd::run(&dir, out, !no_clean)
        }
        #[cfg(feature = "server")]
        Command::Dev { dir, port, open } => {
            let dir = dir.unwrap_or_else(|| PathBuf::from("."));
            dev::run(&dir, port, open)
        }
        #[cfg(feature = "server")]
        Command::Gallery {
            components_dir,
            port,
            open,
        } => {
            let dir = components_dir.unwrap_or_else(|| {
                if PathBuf::from("components").is_dir() {
                    PathBuf::from("components")
                } else {
                    PathBuf::from(".")
                }
            });
            gallery::run(&dir, port, open)
        }
    }
}
