//! The `insular check` command.

use std::path::Path;
use std::process::ExitCode;

use insular::Site;
use insular_core::{Template, TemplateError};

use crate::diagnostic;

/// Run `insular check` against a directory.
pub fn run(dir: &Path) -> ExitCode {
    if is_site(dir) {
        check_site(dir)
    } else {
        check_component_tree(dir)
    }
}

fn is_site(dir: &Path) -> bool {
    dir.join("insular.json").is_file() || dir.join("pages").is_dir()
}

fn check_site(dir: &Path) -> ExitCode {
    let site = match Site::load(dir) {
        Ok(site) => site,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let diagnostics = site.check();
    if diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        for diagnostic in &diagnostics {
            diagnostic::print(diagnostic, dir);
        }
        ExitCode::FAILURE
    }
}

fn check_component_tree(dir: &Path) -> ExitCode {
    let entries = insular::site::components::discover(dir);
    if entries.is_empty() {
        eprintln!(
            "error: no site detected and no components found in `{}`",
            dir.display()
        );
        return ExitCode::FAILURE;
    }

    let diagnostics = collect_component_diagnostics(dir, &entries);
    if diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        for diagnostic in &diagnostics {
            diagnostic::print(diagnostic, dir);
        }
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
