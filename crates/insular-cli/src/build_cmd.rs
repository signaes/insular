//! The `insular build` command.

use std::path::Path;
use std::process::ExitCode;

use insular::{BuildOptions, Site};
use serde::Serialize;

use crate::diagnostic;
use crate::environment::home_dir;
use crate::output::Output;

/// Structured output for `insular build`.
#[derive(Serialize)]
struct BuildResult {
    ok: bool,
    pages: usize,
    assets: usize,
    islands: usize,
    out: String,
}

/// Run `insular build` against a directory.
pub fn run(
    dir: &Path,
    out_dir: Option<std::path::PathBuf>,
    clean: bool,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    let home = home_dir();
    let site = match Site::load(dir) {
        Ok(site) => site,
        Err(err) => {
            out.error(&err.to_string());
            return ExitCode::FAILURE;
        }
    };
    if !dry_run {
        let _ = insular::site::tsx::write_authoring_types(dir);
    }

    let options = BuildOptions {
        out: out_dir,
        clean,
        dry_run,
        home,
    };

    match site.build(&options) {
        Ok(report) => {
            let verb = if dry_run { "Would build" } else { "Built" };
            let text = format!(
                "{verb} {} page(s), {} asset(s), {} island(s) → {}",
                report.pages,
                report.assets,
                report.islands,
                report.out.display()
            );
            out.print(
                &text,
                &BuildResult {
                    ok: true,
                    pages: report.pages,
                    assets: report.assets,
                    islands: report.islands,
                    out: report.out.display().to_string(),
                },
            );
            ExitCode::SUCCESS
        }
        Err(insular::SiteError::Diagnostics(diagnostics)) => {
            for diagnostic in &diagnostics {
                if matches!(out, Output::Text) {
                    diagnostic::print(diagnostic, dir);
                }
            }
            let messages: Vec<_> = diagnostics
                .iter()
                .map(|d| BuildDiagnostic {
                    path: d.path.display().to_string(),
                    line: d.line,
                    column: d.column,
                    message: d.message.clone(),
                })
                .collect();
            out.print(
                "",
                &serde_json::json!({ "ok": false, "diagnostics": messages }),
            );
            ExitCode::FAILURE
        }
        Err(err) => {
            out.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}

#[derive(Serialize)]
struct BuildDiagnostic {
    path: String,
    line: usize,
    column: usize,
    message: String,
}
