//! Per-file token and gallery-import checks.

use std::path::Path;

use crate::error::CliError;

use super::imports::parse_imports;
use super::projects::{Project, is_token_definition_file};
use super::references::find_var_references;
use super::report::Report;
use super::rules::check_declarations;
use super::source::{CleanSource, first_non_ws};
use super::tokens::CustomProperties;
use super::walk::{normalize_path, read_text};

pub(super) fn check_project_file(
    root: &Path,
    project: &Project,
    file: &Path,
    rel: &str,
    token_properties: &CustomProperties,
    report: &mut Report,
) -> Result<(), CliError> {
    let is_component = project
        .component_dir
        .is_some_and(|dir| file.starts_with(root.join(dir)));
    let source = read_text(file)?;
    let clean = CleanSource::new(&source);

    check_declarations(
        &clean,
        rel,
        is_component,
        is_token_definition_file(rel),
        report,
    );

    for reference in find_var_references(&clean) {
        if !token_properties.contains(&reference.name) {
            report.fail(
                rel,
                reference.line,
                reference.column,
                format!("undefined token reference {}", reference.name),
            );
        }
    }

    if is_component && project.name == "gallery" {
        check_gallery_imports(root, project, file, rel, &clean, report);
    }

    Ok(())
}

fn check_gallery_imports(
    root: &Path,
    project: &Project,
    file: &Path,
    rel: &str,
    clean: &CleanSource,
    report: &mut Report,
) {
    let imports = parse_imports(clean);
    let token_rel = project.token_file;
    let expected = normalize_path(&root.join(token_rel));
    let parent = file.parent().unwrap_or(Path::new(""));

    if imports.is_empty() {
        report.fail(
            rel,
            1,
            1,
            "gallery component CSS must import the shared tokens",
        );
    }

    for import in imports {
        let resolved = normalize_path(&parent.join(&import.specifier));

        if resolved != expected {
            report.fail(
                rel,
                import.line,
                import.column,
                format!(
                    "import `{}` does not resolve to {token_rel}",
                    import.specifier
                ),
            );
        }
    }

    if !clean.text().trim_start().starts_with("@import") {
        report.fail_clean(
            rel,
            clean,
            first_non_ws(clean.text()),
            "@import must be the first rule",
        );
    }
}
