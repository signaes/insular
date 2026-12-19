//! Component and file hashing for packaged manifests.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

pub(super) fn compute_component_hash(files: &BTreeMap<String, String>) -> String {
    let mut hasher = Sha256::new();

    for (name, hash) in files {
        hasher.update(name.as_bytes());
        hasher.update(b":");
        hasher.update(hash.as_bytes());
        hasher.update(b"\n");
    }
    format!("sha256:{}", hex_bytes(&hasher.finalize()))
}

pub(super) fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_bytes(&hasher.finalize())
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
