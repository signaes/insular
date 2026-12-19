//! Version bump resolution and manifest updating for packaging.

use std::path::Path;

use crate::error::CliError;

use super::manifest::dependencies_json;

pub(super) fn resolve_bump_version(
    component_dir: &Path,
    current_version: &str,
    bump_arg: Option<String>,
) -> Result<String, CliError> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    resolve_bump_version_with(
        component_dir,
        current_version,
        bump_arg,
        &mut stdin.lock(),
        &mut stdout.lock(),
    )
}

pub(super) fn resolve_bump_version_with(
    component_dir: &Path,
    current_version: &str,
    bump_arg: Option<String>,
    reader: &mut dyn std::io::BufRead,
    writer: &mut dyn std::io::Write,
) -> Result<String, CliError> {
    let new_version = match bump_arg {
        Some(v) => v,
        None => prompt_for_version(current_version, reader, writer)?,
    };

    if new_version == current_version {
        return Err(CliError::message(format!(
            "bump version `{new_version}` is the same as the current version"
        )));
    }

    let dist_dir = component_dir.join("dist");
    ensure_version_available(&dist_dir, &new_version)?;

    Ok(new_version)
}

fn ensure_version_available(dist_dir: &Path, new_version: &str) -> Result<(), CliError> {
    if !dist_dir.is_dir() {
        return Ok(());
    }

    let entries = std::fs::read_dir(dist_dir).map_err(|err| CliError::read(dist_dir, err))?;
    ensure_no_matching_version(entries, dist_dir, new_version)
}

pub(super) fn ensure_no_matching_version(
    entries: impl Iterator<Item = std::io::Result<std::fs::DirEntry>>,
    dist_dir: &Path,
    new_version: &str,
) -> Result<(), CliError> {
    for entry in entries {
        let entry = entry.map_err(|err| CliError::io("cannot read dist entry", err))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();

        if is_version_dir(&name, new_version) {
            return Err(CliError::message(format!(
                "version `{new_version}` already exists in `{}`",
                dist_dir.display()
            )));
        }
    }

    Ok(())
}

fn is_version_dir(name: &str, new_version: &str) -> bool {
    name.strip_prefix('v') == Some(new_version)
}

pub(super) fn write_bumped_manifest(
    manifest_path: &Path,
    name: &str,
    version: &str,
    dependencies: &[String],
    dry_run: bool,
) -> Result<(), CliError> {
    if dry_run {
        return Ok(());
    }

    let updated_manifest = format!(
        "{{\"name\":{name:?},\"version\":{version:?}{deps}}}",
        deps = dependencies_json(dependencies)
    );
    std::fs::write(manifest_path, updated_manifest)
        .map_err(|err| CliError::write(manifest_path, err))?;
    Ok(())
}

fn prompt_for_version(
    current_version: &str,
    reader: &mut dyn std::io::BufRead,
    writer: &mut dyn std::io::Write,
) -> Result<String, CliError> {
    write!(
        writer,
        "Current version is `{current_version}`. Enter new version: "
    )
    .map_err(|err| CliError::io("cannot write prompt", err))?;
    writer
        .flush()
        .map_err(|err| CliError::io("cannot flush prompt", err))?;

    let mut input = String::new();
    reader
        .read_line(&mut input)
        .map_err(|err| CliError::io("cannot read version", err))?;

    let trimmed = input.trim();

    if trimmed.is_empty() {
        return Err(CliError::message("version cannot be empty"));
    }
    Ok(trimmed.to_string())
}
