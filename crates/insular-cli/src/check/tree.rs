//! Component-tree checking for `insular check`.

use std::path::Path;
use std::process::ExitCode;

use insular_core::{Template, TemplateError};

use crate::output::Output;

use super::emit_check_result;

pub(super) fn check_component_tree(dir: &Path, out: Output) -> ExitCode {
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

/// Parse every discovered component and collect root-relative diagnostics.
///
/// This helper is separate from `check_component_tree` so tests can assert on
/// the exact paths reported for flat and directory components.
pub(super) fn collect_component_diagnostics(
    dir: &Path,
    entries: &[insular::site::components::ComponentEntry],
) -> Vec<insular_core::Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut aliases =
        insular_core::template::Aliases::new().with_components_root(dir.to_path_buf());

    for entry in entries {
        let sidecar = insular::site::types_sidecar::sidecar_path(&entry.html_path);

        if !sidecar.is_file() {
            continue;
        }

        match insular::site::types_sidecar::parse_file(&sidecar) {
            Ok(schema) => {
                aliases = aliases.with_prop_schema(&entry.html_path, schema);
            }
            Err(errs) => {
                let relative = sidecar.strip_prefix(dir).unwrap_or(&sidecar);

                for mut diagnostic in errs {
                    diagnostic.path = relative.to_path_buf();

                    if seen.insert(diagnostic_key(&diagnostic)) {
                        diagnostics.push(diagnostic);
                    }
                }
            }
        }
    }

    for entry in entries {
        let relative = entry
            .html_path
            .strip_prefix(dir)
            .unwrap_or(&entry.html_path);

        match Template::parse_file_with_aliases(&entry.html_path, &aliases) {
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
