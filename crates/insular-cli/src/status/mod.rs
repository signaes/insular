//! The `insular status` command.
//!
//! Reports a high-level view of a project: its root directory, discovered
//! components, configured aliases and themes, lock-file entries, and any
//! snapshot baselines that are still pending.

mod gather;
mod pending;
mod report;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::output::Output;

use gather::gather_status;
use report::format_status;

/// Structured output for `insular status`.
#[derive(Serialize)]
pub(super) struct StatusResult {
    pub(super) ok: bool,
    pub(super) root: String,
    pub(super) components: Vec<ComponentStatus>,
    pub(super) aliases: Vec<AliasStatus>,
    pub(super) themes: Vec<String>,
    pub(super) lock: Vec<LockStatus>,
    pub(super) pending_snapshots: Vec<PendingSnapshot>,
}

#[derive(Serialize)]
pub(super) struct ComponentStatus {
    pub(super) name: String,
    pub(super) path: String,
    pub(super) shape: &'static str,
    pub(super) has_css: bool,
    pub(super) has_js: bool,
}

#[derive(Serialize)]
pub(super) struct AliasStatus {
    pub(super) alias: String,
    pub(super) path: String,
}

#[derive(Serialize)]
pub(super) struct LockStatus {
    pub(super) name: String,
    pub(super) version: String,
    pub(super) source: String,
    pub(super) hash: String,
    pub(super) dependents: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct PendingSnapshot {
    pub(super) component: String,
    pub(super) fixture: String,
    pub(super) kind: &'static str,
    pub(super) path: String,
}

/// Run `insular status` against a directory.
pub fn run(dir: &Path, output: Output) -> ExitCode {
    match gather_status(dir) {
        Ok(status) => {
            let text = format_status(&status);
            output.print(&text, &status);
            ExitCode::SUCCESS
        }
        Err(err) => {
            output.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}
