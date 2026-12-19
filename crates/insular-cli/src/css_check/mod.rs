//! The `insular check --css` command: static CSS validation.
//!
//! Checks the example stylesheets and the embedded gallery stylesheet for
//! design-token discipline, OKLCH-only colors, contrast ratios in light and
//! dark themes, print rules, and reduced-motion guards.

mod at_rules;
mod blocks;
mod contrast;
mod dark;
mod declarations;
mod files;
mod gallery;
mod imports;
mod keywords;
mod luminance;
mod matchers;
mod oklch;
mod pairs;
mod projects;
mod references;
mod report;
mod rules;
mod source;
mod strip;
mod tokens;
mod units;
mod waivers;
mod walk;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::error::CliError;
use crate::output::Output;

use report::{CssDiagnostic, Report};

/// Structured output for `insular check --css`.
#[derive(Debug, Serialize)]
struct CssCheckResult {
    ok: bool,
    stylesheets: usize,
    passed: Vec<String>,
    diagnostics: Vec<CssDiagnostic>,
}

/// Run the repository CSS static checks rooted at `root`.
pub(crate) fn run(root: &Path, out: Output) -> ExitCode {
    match check_repository(root) {
        Ok(result) => emit_result(result, out),
        Err(err) => {
            out.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}

fn check_repository(root: &Path) -> Result<CssCheckResult, CliError> {
    let css_files = walk::collect_css_files(&root.join("examples"))?;
    let mut report = Report::new();

    projects::check_projects(root, &css_files, &mut report)?;
    gallery::check_gallery_css(root, &mut report)?;

    Ok(CssCheckResult {
        ok: report.diagnostics.is_empty(),
        stylesheets: css_files.len(),
        passed: report.passes,
        diagnostics: report.diagnostics,
    })
}

fn emit_result(result: CssCheckResult, out: Output) -> ExitCode {
    if result.diagnostics.is_empty() {
        let mut text = result.passed.join("\n");

        if !result.passed.is_empty() {
            text.push('\n');
        }

        text.push_str(&format!(
            "\nAll CSS checks passed across {} stylesheet(s).",
            result.stylesheets
        ));
        out.print(&text, &result);
        return ExitCode::SUCCESS;
    }

    match out {
        Output::Text => emit_failure_text(&result),
        Output::Json => out.print("", &result),
    }

    ExitCode::FAILURE
}

fn emit_failure_text(result: &CssCheckResult) {
    for line in &result.passed {
        println!("{line}");
    }

    for diagnostic in &result.diagnostics {
        eprintln!(
            "FAIL {}:{}:{}: {}",
            diagnostic.path, diagnostic.line, diagnostic.column, diagnostic.message
        );
    }

    eprintln!("\n{} CSS check(s) failed.", result.diagnostics.len());
}
