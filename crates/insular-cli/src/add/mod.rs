//! The `insular component add` command.
//!
//! Resolves a component from a URL or local path, verifies file hashes,
//! recursively installs declared dependencies, and updates
//! `insular.lock.json`.

mod fetch;
mod install;
mod lock;
mod manifest;
mod source;
mod verify;

#[cfg(test)]
pub(crate) mod tests;

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::error::CliError;
use crate::lock::LockFile;
use crate::output::Output;

pub(crate) use fetch::ResolvedSource;
pub(crate) use install::install;
pub(crate) use lock::validate_as_name;
pub(crate) use manifest::{parse_manifest, parse_version_manifest, resolve_manifests};
pub(crate) use source::Source;
pub(crate) use verify::{compute_component_hash, sha256_hex};

/// Structured output for `insular component add`.
#[derive(Serialize)]
struct AddResult {
    ok: bool,
    name: String,
    version: String,
    source: String,
    written: usize,
    skipped: usize,
    dependencies: Vec<AddDependency>,
}

#[derive(Serialize)]
struct AddDependency {
    name: String,
    version: String,
    source: String,
}

pub(crate) struct Context<'a> {
    components_dir: &'a Path,
    visited: Vec<String>,
}

impl<'a> Context<'a> {
    pub(crate) fn new(components_dir: &'a Path) -> Self {
        Self {
            components_dir,
            visited: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Resolution {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) source: String,
    pub(crate) written: usize,
    pub(crate) skipped: usize,
    pub(crate) already_installed: bool,
    pub(crate) dependencies: Vec<Resolution>,
}

/// Run `insular component add <url-or-path> [--dir <components-dir>] [--as <name>]`.
pub fn run(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if let Err(err) = add_component(source, components_dir, as_name, dry_run, out) {
        out.error(&err.to_string());
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn add_component(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> Result<(), CliError> {
    let lock_path = LockFile::path_in(components_dir);
    let mut lock = LockFile::load(&lock_path)?;
    let mut ctx = Context::new(components_dir);

    let resolution = install(source, as_name, None, &mut lock, &mut ctx, dry_run, false)?;

    if !dry_run {
        lock.save(&lock_path)?;
    }

    let verb = if dry_run { "Would add" } else { "Added" };
    out.print(
        &format!(
            "{verb} `{name}` version `{version}` from `{source}`",
            name = resolution.name,
            version = resolution.version,
            source = resolution.source
        ),
        &to_add_result(&resolution),
    );
    print_tree(&resolution, "", out);
    Ok(())
}

fn to_add_result(resolution: &Resolution) -> AddResult {
    AddResult {
        ok: true,
        name: resolution.name.clone(),
        version: resolution.version.clone(),
        source: resolution.source.clone(),
        written: resolution.written,
        skipped: resolution.skipped,
        dependencies: resolution
            .dependencies
            .iter()
            .map(|d| AddDependency {
                name: d.name.clone(),
                version: d.version.clone(),
                source: d.source.clone(),
            })
            .collect(),
    }
}

fn print_tree(resolution: &Resolution, prefix: &str, out: Output) {
    let status = if resolution.already_installed {
        " (already installed)"
    } else if is_skipped(resolution) {
        " (skipped)"
    } else {
        ""
    };

    out.print_text(&format!(
        "{prefix}→ {}{status}",
        LockFile::key(&resolution.name, &resolution.version)
    ));

    let new_prefix = format!("{prefix}  ");

    for dep in &resolution.dependencies {
        print_tree(dep, &new_prefix, out);
    }
}

fn is_skipped(resolution: &Resolution) -> bool {
    resolution.written == 0 && resolution.skipped > 0
}
