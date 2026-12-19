//! Component and file hash verification.

use std::collections::BTreeMap;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::CliError;

pub(super) fn local_file_matches(
    local_path: &Path,
    expected_hash: &str,
    force: bool,
    version: &str,
    name: &str,
) -> Result<bool, CliError> {
    if !local_path.is_file() {
        return Ok(false);
    }

    let local_content = std::fs::read(local_path).map_err(|err| CliError::read(local_path, err))?;

    if sha256_hex(&local_content) == expected_hash {
        return Ok(true);
    }

    if !force {
        return Err(CliError::message(format!(
            "version `{version}` of `{name}` already exists locally with a different hash"
        )));
    }

    Ok(false)
}

pub(crate) fn compute_component_hash(files: &BTreeMap<String, String>) -> String {
    let mut hasher = Sha256::new();

    for (name, hash) in files {
        hasher.update(name.as_bytes());
        hasher.update(b":");
        hasher.update(hash.as_bytes());
        hasher.update(b"\n");
    }
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{digest}")
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
