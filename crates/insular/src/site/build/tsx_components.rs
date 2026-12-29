//! TSX component compilation plan for site builds.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

use super::SiteError;
use super::output::insert_output_path;
use crate::site::tsx::{CompiledComponent, TsxError, compile_components};

/// Compile `<root>/components/**/*.tsx` and register artifact outputs.
pub(super) fn plan_tsx_components(
    root: &Path,
    out: &Path,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<CompiledComponent> {
    let components_root = root.join("components");
    if !components_root.is_dir() {
        return Vec::new();
    }
    let components = match compile_components(&components_root) {
        Ok(components) => components,
        Err(error) => {
            diagnostics.push(tsx_diagnostic(root, &error));
            return Vec::new();
        }
    };
    let mut outputs = Vec::with_capacity(components.len() * 2 + 1);
    for component in &components {
        outputs.push(format!("tsx/{}.js", component.manifest.name));
        outputs.push(format!("tsx/{}.html", component.manifest.name));
    }
    if !components.is_empty() {
        outputs.push("tsx/components.json".to_string());
    }
    for relative in outputs {
        let path = out.join(&relative);
        if !insert_output_path(output_paths, &path) {
            diagnostics.push(Diagnostic::new(
                &relative,
                1,
                1,
                format!("output collision at `{}`", path.display()),
            ));
        }
    }
    components
}

/// Write compiled TSX artifacts into the output directory.
pub(super) fn write_tsx_components(
    out: &Path,
    components: &[CompiledComponent],
) -> Result<(), SiteError> {
    if components.is_empty() {
        return Ok(());
    }
    let dir = out.join("tsx");
    std::fs::create_dir_all(&dir)
        .map_err(|error| SiteError::Io(format!("cannot create tsx output: {error}")))?;
    for component in components {
        let js_path = dir.join(format!("{}.js", component.manifest.name));
        std::fs::write(&js_path, &component.js).map_err(|error| {
            SiteError::Io(format!("cannot write `{}`: {error}", js_path.display()))
        })?;
        let html_path = dir.join(format!("{}.html", component.manifest.name));
        std::fs::write(&html_path, &component.template).map_err(|error| {
            SiteError::Io(format!("cannot write `{}`: {error}", html_path.display()))
        })?;
    }
    let manifest_path = dir.join("components.json");
    std::fs::write(
        &manifest_path,
        crate::site::tsx::components_json(components),
    )
    .map_err(|error| {
        SiteError::Io(format!(
            "cannot write `{}`: {error}",
            manifest_path.display()
        ))
    })?;
    Ok(())
}

fn tsx_diagnostic(_root: &Path, error: &TsxError) -> Diagnostic {
    Diagnostic::new("components", 1, 1, error.to_string())
}
