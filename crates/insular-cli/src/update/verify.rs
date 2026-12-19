//! Local modification checks and manifest readers for installed components.

use std::path::Path;

use crate::add;
use crate::error::CliError;

pub(super) fn read_root_version(component_dir: &Path) -> Result<String, CliError> {
    let manifest_path = component_dir.join("manifest.json");
    let source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| CliError::read(&manifest_path, err))?;
    let (_, version, _) = add::parse_manifest(&source)?;
    Ok(version)
}

pub(super) fn read_root_name(component_dir: &Path) -> Result<String, CliError> {
    let manifest_path = component_dir.join("manifest.json");
    let source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| CliError::read(&manifest_path, err))?;
    let (name, _, _) = add::parse_manifest(&source)?;
    Ok(name)
}

pub(super) fn verify_no_local_modifications(
    component_dir: &Path,
    version: &str,
    expected_hash: &str,
    name: &str,
) -> Result<(), CliError> {
    let actual_hash = compute_installed_hash(component_dir, version).map_err(|err| {
        CliError::with_source(
            format!("component `{name}` has local modifications; revert them before updating"),
            err,
        )
    })?;

    if actual_hash != expected_hash {
        return Err(CliError::message(format!(
            "component `{name}` has local modifications; revert them before updating"
        )));
    }
    Ok(())
}

fn compute_installed_hash(component_dir: &Path, version: &str) -> Result<String, CliError> {
    let version_dir = component_dir.join("dist").join(format!("v{version}"));
    let manifest_path = version_dir.join("manifest.json");
    let source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| CliError::read(&manifest_path, err))?;
    let manifest = add::parse_version_manifest(&source)?;

    for (file_name, expected_hash) in &manifest.files {
        let file_path = version_dir.join(file_name);
        let content = std::fs::read(&file_path).map_err(|err| CliError::read(&file_path, err))?;
        let actual_hash = add::sha256_hex(&content);

        if actual_hash != *expected_hash {
            return Err(CliError::message(format!(
                "file `{file_name}` in `{name}@{version}` has been modified locally",
                name = manifest.name
            )));
        }
    }

    Ok(add::compute_component_hash(&manifest.files))
}
