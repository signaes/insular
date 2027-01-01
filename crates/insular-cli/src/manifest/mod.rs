//! Component manifest parsing and serialization.
//!
//! A component directory has a root `manifest.json` (`name`, `version`, and
//! optional `dependencies`) and each packaged version has a version manifest
//! adding `hash` and `files`. Both parse through this module and serialize
//! through [`insular_core::json::encode`], so validation, escaping, and key
//! order stay consistent across `component package`, `add`, `update`, and
//! `clone`.

mod encode;
mod parse;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::error::CliError;

use encode::{encode_manifest, encode_version_manifest};
use parse::{parse_dependencies, parse_files, parse_object, required_string};

/// A component root manifest.
pub(crate) struct Manifest {
    /// Component name.
    pub(crate) name: String,

    /// Current version.
    pub(crate) version: String,

    /// Dependency source strings, in manifest order.
    pub(crate) dependencies: Vec<String>,
}

/// A packaged version manifest.
pub(crate) struct VersionManifest {
    /// Component name.
    pub(crate) name: String,

    /// Packaged version.
    pub(crate) version: String,

    /// Component hash over all files.
    pub(crate) hash: String,

    /// File name to SHA-256 hex digest, sorted by file name.
    pub(crate) files: BTreeMap<String, String>,

    /// Dependency source strings, in manifest order.
    pub(crate) dependencies: Vec<String>,
}

impl Manifest {
    /// Parse a root `manifest.json` document.
    pub(crate) fn parse(source: &str) -> Result<Self, CliError> {
        let map = parse_object(source, "manifest")?;

        Ok(Self {
            name: required_string(&map, "name")?,
            version: required_string(&map, "version")?,
            dependencies: parse_dependencies(&map)?,
        })
    }

    /// Encode the root manifest as compact deterministic JSON.
    pub(crate) fn to_json(&self) -> String {
        encode_manifest(self)
    }
}

impl VersionManifest {
    /// Parse a version `manifest.json` document.
    pub(crate) fn parse(source: &str) -> Result<Self, CliError> {
        let map = parse_object(source, "version manifest")?;
        let name = required_string(&map, "name")?;
        let version = required_string(&map, "version")?;
        let hash = required_string(&map, "hash")?;
        let files = parse_files(&map)?;
        let dependencies = parse_dependencies(&map)?;

        Ok(Self {
            name,
            version,
            hash,
            files,
            dependencies,
        })
    }

    /// Encode the version manifest as compact deterministic JSON.
    pub(crate) fn to_json(&self) -> String {
        encode_version_manifest(self)
    }
}
