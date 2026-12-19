//! The `insular component update` and `insular component downgrade` commands.
//!
//! These commands mutate components installed via `insular component add`. They
//! refuse to act on cloned components, detect local modifications, verify
//! hashes, and update `insular.lock.json` while preserving dependents.

mod all;
mod execute;
mod one;
mod plan;
mod target;
mod verify;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use crate::git::GitRef;
use crate::output::Output;

use all::run_update_all;
use one::update_one;
use plan::Kind;

/// Execution options shared by the update and downgrade commands.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Replacement git ref, if any.
    pub git_ref: Option<GitRef>,

    /// Overwrite a version whose local hash differs from the remote.
    pub force: bool,

    /// Skip the confirmation prompt.
    pub yes: bool,

    /// Describe the change without writing any files.
    pub dry_run: bool,
}

/// Run `insular component update <path> [--version] ...` or `update --all ...`.
pub fn run_update(
    path: Option<&str>,
    all: bool,
    components_dir: &Path,
    version: Option<&str>,
    options: &Options,
    out: Output,
) -> ExitCode {
    if has_path_with_all(all, path) {
        out.error("cannot pass a path with `--all`");
        return ExitCode::FAILURE;
    }

    if all {
        return run_update_all(components_dir, version, options, out);
    }

    let Some(path) = path else {
        out.error("missing component path; pass a path or use `--all`");
        return ExitCode::FAILURE;
    };

    match update_one(path, components_dir, version, options, Kind::Update, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            out.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}

/// Run `insular component downgrade <path> --version ...`.
pub fn run_downgrade(
    path: &str,
    components_dir: &Path,
    version: &str,
    options: &Options,
    out: Output,
) -> ExitCode {
    match update_one(
        path,
        components_dir,
        Some(version),
        options,
        Kind::Downgrade,
        out,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            out.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}

fn has_path_with_all(all: bool, path: Option<&str>) -> bool {
    all && path.is_some()
}

pub(super) fn json_requires_yes(options: &Options, out: Output) -> bool {
    !options.yes && matches!(out, Output::Json)
}
