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
    let files = collect_html_files(dir);
    if files.is_empty() {
        eprintln!(
            "error: no site detected and no `.html` files found in `{}`",
            dir.display()
        );
        return ExitCode::FAILURE;
    }

    let mut diagnostics = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for path in files {
        let relative = path.strip_prefix(dir).unwrap_or(&path);
        match Template::parse_file(&path) {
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

    if diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        for diagnostic in &diagnostics {
            diagnostic::print(diagnostic, dir);
        }
        ExitCode::FAILURE
    }
}

fn collect_html_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();

    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(collect_html_files(&path));
            } else if path.extension().and_then(|s| s.to_str()) == Some("html") {
                files.push(path);
            }
        }
    }

    files.sort();
    files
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
