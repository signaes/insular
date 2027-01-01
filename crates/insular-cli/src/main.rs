//! CLI entry point for the `insular` static-site generator.
//!
//! This crate is the only `insular` crate that takes third-party dependencies.
//! The heavier server dependencies (`axum`, `tokio`, `notify`, …) are optional
//! and only enabled by the `server` feature, which powers the `dev` and
//! `gallery` subcommands.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::process::ExitCode;

mod add;
mod build_cmd;
mod check;
mod cli;
mod clone;
mod completions;
mod convert_cmd;
mod css_check;
#[cfg(feature = "server")]
mod dev;
mod diagnostic;
mod dir;
mod docs_cmd;
#[cfg(feature = "email")]
mod email_cmd;
mod environment;
mod error;
#[cfg(feature = "server")]
mod gallery;
mod generate;
mod git;
mod health;
mod lock;
mod manifest;
mod new;
mod output;
mod package;
mod status;
mod test_cmd;
mod update;
mod version_cmd;

fn main() -> ExitCode {
    cli::run()
}
