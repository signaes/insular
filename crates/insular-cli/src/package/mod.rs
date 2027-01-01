//! The `insular component package` command.

mod bump;
mod fs;
mod hash;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::error::CliError;
use crate::manifest::{Manifest, VersionManifest};
use crate::output::Output;

use bump::{resolve_bump_version, write_bumped_manifest};
use fs::{warn_ts_shadow, write_if_not_dry_run};
use hash::{compute_component_hash, sha256_hex};

/// Structured output for `insular component package`.
#[derive(Serialize)]
struct PackageResult {
    ok: bool,
    name: String,
    version: String,
    version_dir: String,
    files: Vec<String>,
}

/// Run `insular component package [component-dir]`.
pub fn run(
    component_dir: &Path,
    bump: Option<Option<String>>,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if let Err(err) = package_component(component_dir, bump, dry_run, out) {
        out.error(&err.to_string());
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn find_sidecar(component_dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    let directory_sidecar = component_dir.join("types.ts");

    if directory_sidecar.is_file() {
        return Some(directory_sidecar);
    }

    let flat_sidecar = component_dir.join(format!("{name}.types.ts"));

    flat_sidecar.is_file().then_some(flat_sidecar)
}

fn format_sidecar_diagnostics(diagnostics: &[insular_core::Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{}:{}:{}: {}",
                diagnostic.path.display(),
                diagnostic.line,
                diagnostic.column,
                diagnostic.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn package_component(
    component_dir: &Path,
    bump: Option<Option<String>>,
    dry_run: bool,
    out: Output,
) -> Result<(), CliError> {
    let manifest_path = component_dir.join("manifest.json");
    let manifest_source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| CliError::read(&manifest_path, err))?;
    let mut manifest = Manifest::parse(&manifest_source)?;

    if let Some(bump_arg) = bump {
        manifest.version = resolve_bump_version(component_dir, &manifest.version, bump_arg)?;
        write_bumped_manifest(&manifest_path, &manifest, dry_run)?;
    }

    let Manifest {
        name,
        version,
        dependencies,
    } = manifest;

    let sidecar = match find_sidecar(component_dir, &name) {
        Some(path) => {
            let source =
                std::fs::read_to_string(&path).map_err(|err| CliError::read(&path, err))?;
            if let Err(diagnostics) = insular::site::types_sidecar::parse_source(&source, &path) {
                return Err(CliError::message(format_sidecar_diagnostics(&diagnostics)));
            }
            Some(source)
        }
        None => None,
    };

    let mut files = BTreeMap::new();
    let mut copied = 0;

    let version_dir = component_dir.join("dist").join(format!("v{version}"));

    if !dry_run {
        std::fs::create_dir_all(&version_dir).map_err(|err| CliError::create(&version_dir, err))?;
    }

    let html_name = format!("{name}.html");
    let css_name = format!("{name}.css");
    let tsx_name = format!("{name}.tsx");
    let js_name = format!("{name}.js");
    let ts_name = format!("{name}.ts");

    for (source_name, target_name) in [
        (html_name.clone(), html_name.clone()),
        (css_name.clone(), css_name.clone()),
        (tsx_name.clone(), tsx_name.clone()),
    ] {
        let source = component_dir.join(&source_name);

        if !source.is_file() {
            continue;
        }

        let content = std::fs::read(&source).map_err(|err| CliError::read(&source, err))?;
        let hash = sha256_hex(&content);

        let target = version_dir.join(&target_name);

        if !dry_run {
            std::fs::write(&target, &content).map_err(|err| CliError::write(&target, err))?;
        }

        files.insert(target_name, hash);
        copied += 1;
    }

    let ts_source = component_dir.join(&ts_name);
    let js_source = component_dir.join(&js_name);

    if let Some(source) = &sidecar {
        let content = source.as_bytes();
        let hash = sha256_hex(content);
        let target = version_dir.join("types.ts");
        write_if_not_dry_run(&target, content, dry_run)?;

        files.insert("types.ts".to_string(), hash);
        copied += 1;
    }

    if ts_source.is_file() {
        warn_ts_shadow(&ts_source, &js_source, out);

        let source =
            std::fs::read_to_string(&ts_source).map_err(|err| CliError::read(&ts_source, err))?;
        let compiled =
            insular::ts_compile::compile_typescript_to_javascript(&source, &ts_source)
                .map_err(|err| CliError::message(format!("cannot compile TypeScript: {err}")))?;
        let content = compiled.into_bytes();
        let hash = sha256_hex(&content);

        let target = version_dir.join(&js_name);
        write_if_not_dry_run(&target, &content, dry_run)?;

        files.insert(js_name.clone(), hash);
        copied += 1;
    } else if js_source.is_file() {
        let content = std::fs::read(&js_source).map_err(|err| CliError::read(&js_source, err))?;
        let hash = sha256_hex(&content);

        let target = version_dir.join(&js_name);
        write_if_not_dry_run(&target, &content, dry_run)?;

        files.insert(js_name.clone(), hash);
        copied += 1;
    }

    if copied == 0 {
        return Err(CliError::message(format!(
            "component `{name}` has no files to package (expected one of {html_name}, {css_name}, {tsx_name}, {js_name}, {ts_name}, types.ts)"
        )));
    }

    let component_hash = compute_component_hash(&files);
    let file_names: Vec<String> = files.keys().cloned().collect();
    let version_manifest = VersionManifest {
        name: name.clone(),
        version: version.clone(),
        hash: component_hash,
        files,
        dependencies,
    };
    let version_manifest_path = version_dir.join("manifest.json");

    if !dry_run {
        std::fs::write(
            &version_manifest_path,
            version_manifest.to_json().into_bytes(),
        )
        .map_err(|err| CliError::write(&version_manifest_path, err))?;
    }

    let version_dir_string = version_dir.display().to_string();
    let verb = if dry_run { "Would package" } else { "Packaged" };
    out.print(
        &format!(
            "{verb} `{}` version `{}` into `{}`",
            name,
            version,
            version_dir.display()
        ),
        &PackageResult {
            ok: true,
            name: name.clone(),
            version: version.clone(),
            version_dir: version_dir_string,
            files: file_names,
        },
    );
    Ok(())
}
