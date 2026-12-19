//! Target version and component name resolution.

use std::path::{Path, PathBuf};

use crate::add;
use crate::error::CliError;

use super::plan::Kind;

pub(super) fn resolve_target_version(
    source: &add::ResolvedSource,
    requested: Option<&str>,
    current_version: &str,
    kind: Kind,
) -> Result<String, CliError> {
    let target = match requested {
        Some(v) => v.to_string(),
        None => {
            let root_source = source.root_manifest()?;
            let (_, default_version, _) = add::parse_manifest(&root_source)?;
            default_version
        }
    };

    if is_invalid_downgrade(kind, &target, current_version) {
        return Err(CliError::message(format!(
            "downgrade target `{target}` must be lower than current `{current_version}`"
        )));
    }

    Ok(target)
}

fn is_invalid_downgrade(kind: Kind, target: &str, current_version: &str) -> bool {
    kind == Kind::Downgrade && !version_less(target, current_version)
}

fn version_less(a: &str, b: &str) -> bool {
    let a_parts: Vec<u32> = a.split('.').filter_map(|s| s.parse().ok()).collect();
    let b_parts: Vec<u32> = b.split('.').filter_map(|s| s.parse().ok()).collect();

    for (a_part, b_part) in a_parts.iter().zip(b_parts.iter()) {
        if a_part != b_part {
            return a_part < b_part;
        }
    }

    a_parts.len() < b_parts.len()
}

pub(super) fn resolve_name(path: &str, components_dir: &Path) -> Result<String, CliError> {
    let path = PathBuf::from(path);
    let resolved = if path.is_absolute() {
        path
    } else {
        components_dir.join(&path)
    };

    if !resolved.is_dir() {
        return Err(CliError::message(format!(
            "component path `{}` not found",
            resolved.display()
        )));
    }

    resolved
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            CliError::message(format!("invalid component path `{}`", resolved.display()))
        })
}
