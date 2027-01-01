//! Deterministic JSON encoding for component manifests.

use std::collections::BTreeMap;

use insular_core::Value;

use super::{Manifest, VersionManifest};

pub(super) fn encode_manifest(manifest: &Manifest) -> String {
    let map = manifest_map(&manifest.name, &manifest.version, &manifest.dependencies);
    insular_core::json::encode(&Value::Map(map))
}

pub(super) fn encode_version_manifest(manifest: &VersionManifest) -> String {
    let mut map = manifest_map(&manifest.name, &manifest.version, &manifest.dependencies);
    map.insert("hash".to_string(), Value::Str(manifest.hash.clone().into()));
    map.insert("files".to_string(), encode_string_map(&manifest.files));
    insular_core::json::encode(&Value::Map(map))
}

fn manifest_map(name: &str, version: &str, dependencies: &[String]) -> BTreeMap<String, Value> {
    let mut map = BTreeMap::new();
    map.insert("name".to_string(), Value::Str(name.to_string().into()));
    map.insert(
        "version".to_string(),
        Value::Str(version.to_string().into()),
    );

    if !dependencies.is_empty() {
        map.insert(
            "dependencies".to_string(),
            Value::List(
                dependencies
                    .iter()
                    .map(|dependency| Value::Str(dependency.clone().into()))
                    .collect(),
            ),
        );
    }

    map
}

fn encode_string_map(map: &BTreeMap<String, String>) -> Value {
    Value::Map(
        map.iter()
            .map(|(key, value)| (key.clone(), Value::Str(value.clone().into())))
            .collect(),
    )
}
