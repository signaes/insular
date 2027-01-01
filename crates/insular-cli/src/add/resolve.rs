//! Manifest resolution for component sources.

use crate::error::CliError;
use crate::manifest::{Manifest, VersionManifest};

use super::fetch::ResolvedSource;

pub(crate) fn resolve_manifests(source: &ResolvedSource) -> Result<VersionManifest, CliError> {
    let version = match &source.version {
        Some(version) => version.clone(),
        None => Manifest::parse(&source.root_manifest()?)?.version,
    };

    let resolved = VersionManifest::parse(&source.version_manifest(&version)?)?;

    if resolved.version != version {
        return Err(CliError::message(format!(
            "version manifest claims version `{}` but requested `{version}`",
            resolved.version
        )));
    }

    Ok(resolved)
}
