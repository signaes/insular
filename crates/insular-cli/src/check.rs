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

    if diagnostics.is_empty() {
        ExitCode::SUCCESS
    } else {
        for diagnostic in &diagnostics {
            diagnostic::print(diagnostic, dir);
        }
        ExitCode::FAILURE
    }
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
