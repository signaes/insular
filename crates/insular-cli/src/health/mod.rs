//! The `insular health` command.
//!
//! Runs a battery of diagnostic checks against a project and reports
//! structural, parse, build, lock, and snapshot health. Exits non-zero when
//! any check reports an error.

mod checks;
mod components;
mod report;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::environment::home_dir;
use crate::output::Output;

use checks::check_health;
use report::format_health;

/// Status of a single health check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum CheckStatus {
    /// Everything is fine.
    Ok,

    /// Not a failure, but worth noting (e.g. pending snapshots).
    Warning,

    /// A problem that causes `health` to exit non-zero.
    Error,
}

/// One named check in the health report.
#[derive(Serialize)]
pub(super) struct HealthCheck {
    pub(super) name: &'static str,
    pub(super) status: CheckStatus,
    pub(super) message: String,
    pub(super) details: Vec<String>,
}

/// Structured output for `insular health`.
#[derive(Serialize)]
pub(super) struct HealthResult {
    pub(super) ok: bool,
    pub(super) root: String,
    pub(super) checks: Vec<HealthCheck>,
}

/// Run `insular health` against a directory.
pub fn run(dir: &Path, output: Output) -> ExitCode {
    let home = home_dir();

    match check_health(dir, home.as_deref()) {
        Ok(result) => {
            let text = format_health(&result);
            output.print(&text, &result);

            if result.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            output.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}
