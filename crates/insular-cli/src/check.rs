//! The `insular check` command.

use std::path::Path;
use std::process::ExitCode;

use insular::Site;
use insular_core::{Diagnostic, Template, TemplateError};
use serde::Serialize;

use crate::diagnostic;
use crate::output::Output;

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

fn check_component_tree(dir: &Path, out: Output) -> ExitCode {
    let entries = insular::site::components::discover(dir);
    if entries.is_empty() {
        out.error(&format!(
            "no site detected and no components found in `{}`",
            dir.display()
        ));
        return ExitCode::FAILURE;
    }

    let diagnostics = collect_component_diagnostics(dir, &entries);
    emit_check_result(dir, &diagnostics, out)
}

fn emit_check_result(dir: &Path, diagnostics: &[Diagnostic], out: Output) -> ExitCode {
    if diagnostics.is_empty() {
        out.print(
            "No problems found.",
            &CheckResult {
                ok: true,
                diagnostics: vec![],
            },
        );
        ExitCode::SUCCESS
    } else {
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
}

/// Parse every discovered component and collect root-relative diagnostics.
///
/// This helper is separate from `check_component_tree` so tests can assert on
/// the exact paths reported for flat and directory components.
fn collect_component_diagnostics(
    dir: &Path,
    entries: &[insular::site::components::ComponentEntry],
) -> Vec<insular_core::Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for entry in entries {
        let relative = entry
            .html_path
            .strip_prefix(dir)
            .unwrap_or(&entry.html_path);
        match Template::parse_file(&entry.html_path) {
            Ok(_) => {}
            Err(TemplateError { diagnostics: errs }) => {
                for mut diagnostic in errs {
                    // Make paths root-relative for stable output.
                    diagnostic.path = relative.to_path_buf();
                    if seen.insert(diagnostic_key(&diagnostic)) {
                        diagnostics.push(diagnostic);
                    }
                }
            }
        }
    }

    diagnostics
}

fn diagnostic_key(diagnostic: &insular_core::Diagnostic) -> String {
    format!(
        "{}:{}:{}:{}",
        diagnostic.path.display(),
        diagnostic.line,
        diagnostic.column,
        diagnostic.message
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> std::path::PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-check-tests-{n}"));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &std::path::Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    #[test]
    fn check_prefers_flat_component_over_directory() {
        let dir = temp_dir();
        // Flat component is valid; directory component with malformed syntax
        // should be ignored because flat wins.
        write_file(&dir.join("button.html"), "<button>Flat</button>");
        write_file(&dir.join("button/button.html"), "<button>");

        let entries = insular::site::components::discover(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].html_path, dir.join("button.html"));

        let diagnostics = collect_component_diagnostics(&dir, &entries);
        assert!(diagnostics.is_empty());

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn check_reports_directory_component_error_path() {
        let dir = temp_dir();
        write_file(
            &dir.join("card/card.html"),
            r#"<article :bad="true"></article>"#,
        );

        let entries = insular::site::components::discover(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].html_path, dir.join("card/card.html"));

        let diagnostics = collect_component_diagnostics(&dir, &entries);
        assert!(!diagnostics.is_empty());
        assert!(
            diagnostics
                .iter()
                .any(|d| d.path == std::path::PathBuf::from("card/card.html")),
            "expected at least one diagnostic pointing to card/card.html"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn check_succeeds_for_valid_directory_component() {
        let dir = temp_dir();
        write_file(&dir.join("card/card.html"), "<article>Card</article>");

        let entries = insular::site::components::discover(&dir);
        let diagnostics = collect_component_diagnostics(&dir, &entries);
        assert!(diagnostics.is_empty());

        fs::remove_dir_all(&dir).ok();
    }
}
