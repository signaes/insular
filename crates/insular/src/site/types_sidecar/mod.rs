//! Optional type-only `Props` sidecars for HTML components.
//!
//! A flat component `components/button.html` declares props in
//! `components/button.types.ts`; a directory component
//! `components/button/button.html` (and a versioned component or its
//! `dist/v<version>/` directory, which contain `manifest.json`) uses
//! `components/button/types.ts` beside its template. Absent sidecars keep
//! component props permissive.

use std::path::{Path, PathBuf};

use insular_core::Diagnostic;
use insular_core::template::analyze::Aliases;
use insular_core::template::prop_schema::ComponentProps;

mod parse;

pub use self::parse::parse_source;

/// Return the sidecar path for a component template.
pub fn sidecar_path(component_path: &Path) -> PathBuf {
    let Some(parent) = component_path.parent() else {
        return component_path.with_extension("types.ts");
    };

    if is_directory_component(component_path, parent) {
        parent.join("types.ts")
    } else {
        component_path.with_extension("types.ts")
    }
}

fn is_directory_component(component_path: &Path, parent: &Path) -> bool {
    let stem_matches = parent
        .file_name()
        .is_some_and(|dir| component_path.file_stem().is_some_and(|stem| stem == dir));

    stem_matches || parent.join("manifest.json").is_file()
}

/// Read, parse, and validate a sidecar file.
pub fn parse_file(path: &Path) -> Result<ComponentProps, Vec<Diagnostic>> {
    let source = match std::fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            return Err(vec![Diagnostic::new(
                path,
                1,
                1,
                format!("cannot read types sidecar: {error}"),
            )]);
        }
    };

    parse_source(&source, path)
}

/// Load a component's sidecar when present and valid.
///
/// Missing sidecars and invalid sidecars both return `None`; site checks and
/// test runs report the diagnostics separately.
pub fn load_props(component_path: &Path) -> Option<ComponentProps> {
    let sidecar = sidecar_path(component_path);

    if !sidecar.is_file() {
        return None;
    }

    parse_file(&sidecar).ok()
}

/// Load every valid component sidecar under `components_root` into `aliases`.
///
/// Invalid sidecars produce diagnostics with paths relative to `site_root`.
pub(crate) fn load_sidecars(
    site_root: &Path,
    components_root: &Path,
    mut aliases: Aliases,
) -> (Aliases, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();

    for component_path in component_files(components_root) {
        let sidecar = sidecar_path(&component_path);

        if !sidecar.is_file() {
            continue;
        }

        let display = sidecar
            .strip_prefix(site_root)
            .unwrap_or(&sidecar)
            .to_path_buf();

        match parse_file(&sidecar) {
            Ok(props) => {
                aliases = aliases.with_prop_schema(&component_path, props);
            }
            Err(mut findings) => {
                for diagnostic in &mut findings {
                    diagnostic.path = display.clone();
                }
                diagnostics.extend(findings);
            }
        }
    }

    (aliases, diagnostics)
}

/// Return the `.html` and `.svg` component files under `root`, sorted.
pub(crate) fn component_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_component_files(root, &mut files);
    files.sort();
    files
}

fn collect_component_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();

    for path in paths {
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }

        if path.is_dir() {
            collect_component_files(&path, files);
            continue;
        }

        let is_component = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext, "html" | "svg"));
        if is_component {
            files.push(path);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
