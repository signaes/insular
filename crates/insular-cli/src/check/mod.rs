//! The `insular check` command.

mod tree;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use insular::Site;
use insular_core::Diagnostic;
use serde::Serialize;

use crate::diagnostic;
use crate::output::Output;

use tree::check_component_tree;

/// Structured output for `insular check`.
#[derive(Serialize)]
struct CheckResult {
    ok: bool,
    diagnostics: Vec<CheckDiagnostic>,
}

#[derive(Serialize)]
struct CheckDiagnostic {
    path: String,
    line: usize,
    column: usize,
    message: String,
}

/// Run `insular check` against a directory.
pub fn run(dir: &Path, out: Output) -> ExitCode {
    if is_site(dir) {
        check_site(dir, out)
    } else {
        check_component_tree(dir, out)
    }
}

fn is_site(dir: &Path) -> bool {
    dir.join("insular.json").is_file() || dir.join("pages").is_dir()
}

fn check_site(dir: &Path, out: Output) -> ExitCode {
    let _ = insular::site::tsx::write_authoring_types(dir);
    let site = match Site::load(dir) {
        Ok(site) => site,
        Err(err) => {
            out.error(&err.to_string());
            return ExitCode::FAILURE;
        }
    };

    let diagnostics = site.check();
    emit_check_result(dir, &diagnostics, out)
}

pub(super) fn emit_check_result(dir: &Path, diagnostics: &[Diagnostic], out: Output) -> ExitCode {
    if diagnostics.is_empty() {
        out.print(
            "No problems found.",
            &CheckResult {
                ok: true,
                diagnostics: vec![],
            },
        );
        return ExitCode::SUCCESS;
    }

    for diagnostic in diagnostics {
        if matches!(out, Output::Text) {
            diagnostic::print(diagnostic, dir);
        }
    }

    let json_diagnostics: Vec<CheckDiagnostic> = diagnostics
        .iter()
        .map(|d| CheckDiagnostic {
            path: d.path.display().to_string(),
            line: d.line,
            column: d.column,
            message: d.message.clone(),
        })
        .collect();

    out.print(
        "",
        &CheckResult {
            ok: false,
            diagnostics: json_diagnostics,
        },
    );
    ExitCode::FAILURE
}
