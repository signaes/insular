//! The `insular package` command.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sha2::{Digest, Sha256};

/// Run `insular package [component-dir]`.
pub fn run(component_dir: &Path) -> ExitCode {
    if let Err(err) = package_component(component_dir) {
        eprintln!("error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn package_component(component_dir: &Path) -> Result<(), String> {
    let manifest_path = component_dir.join("manifest.json");
    let manifest_source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| format!("cannot read `{}`: {err}", manifest_path.display()))?;
    let (name, version) = parse_manifest(&manifest_source)?;

    let mut files = BTreeMap::new();
    let file_names = [
        format!("{name}.html"),
        format!("{name}.css"),
        format!("{name}.js"),
    ];
    let mut copied = 0;

    let version_dir = component_dir.join("dist").join(format!("v{version}"));
    std::fs::create_dir_all(&version_dir)
        .map_err(|err| format!("cannot create `{}`: {err}", version_dir.display()))?;

    for file_name in &file_names {
        let source = component_dir.join(file_name);
        if !source.is_file() {
            continue;
        }

        let content = std::fs::read(&source)
            .map_err(|err| format!("cannot read `{}`: {err}", source.display()))?;
        let hash = sha256_hex(&content);

        let target = version_dir.join(file_name);
        std::fs::write(&target, &content)
            .map_err(|err| format!("cannot write `{}`: {err}", target.display()))?;

        files.insert(file_name.clone(), hash);
        copied += 1;
    }

    if copied == 0 {
        return Err(format!(
            "component `{name}` has no files to package (expected one of {file_names:?})"
        ));
    }

    let version_manifest = VersionManifest {
        name: name.clone(),
        version: version.clone(),
        files,
    };
    let version_manifest_path = version_dir.join("manifest.json");
    std::fs::write(
        &version_manifest_path,
        version_manifest.to_json().into_bytes(),
    )
    .map_err(|err| format!("cannot write `{}`: {err}", version_manifest_path.display()))?;

    println!(
        "Packaged `{}` version `{}` into `{}`",
        name,
        version,
        version_dir.display()
    );
    Ok(())
}

fn parse_manifest(source: &str) -> Result<(String, String), String> {
    let value = insular_core::json::decode(source).map_err(|err| err.to_string())?;
    let insular_core::Value::Map(map) = value else {
        return Err("manifest must be a JSON object".to_string());
    };

    let name = match map.get("name") {
        Some(insular_core::Value::Str(s)) => s.to_string(),
        Some(_) => return Err("manifest `name` must be a string".to_string()),
        None => return Err("manifest is missing `name`".to_string()),
    };

    let version = match map.get("version") {
        Some(insular_core::Value::Str(s)) => s.to_string(),
        Some(_) => return Err("manifest `version` must be a string".to_string()),
        None => return Err("manifest is missing `version`".to_string()),
    };

    Ok((name, version))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let result = hasher.finalize();
    result.iter().map(|b| format!("{b:02x}")).collect()
}

struct VersionManifest {
    name: String,
    version: String,
    files: BTreeMap<String, String>,
}

impl VersionManifest {
    fn to_json(&self) -> String {
        let files = self
            .files
            .iter()
            .map(|(k, v)| format!("{k:?}:{v:?}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"name\":{name:?},\"version\":{version:?},\"files\":{{{files}}}}}",
            name = self.name,
            version = self.version
        )
    }
}

/// Resolve a component directory argument.
///
/// If the argument is a directory containing `manifest.json`, use it. If it is a
/// path like `components/<name>`, use it. Otherwise default to the current
/// directory.
pub fn resolve_component_dir(input: Option<&Path>) -> PathBuf {
    input
        .map(Path::to_path_buf)
        .filter(|p| p.is_dir() || p.join("manifest.json").is_file())
        .unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_package_{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(dir: &Path, name: &str, content: &str) {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn packages_component_files_into_dist() {
        let dir = temp_dir();
        write_file(
            &dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button.html", "<button>Hi</button>");
        write_file(&dir, "button.css", "button { color: red; }");

        package_component(&dir).unwrap();

        assert!(dir.join("dist/v1.0.0/button.html").is_file());
        assert!(dir.join("dist/v1.0.0/button.css").is_file());
        assert!(!dir.join("dist/v1.0.0/button.js").exists());

        let manifest = std::fs::read_to_string(dir.join("dist/v1.0.0/manifest.json")).unwrap();
        assert!(manifest.contains("\"name\":\"button\""));
        assert!(manifest.contains("\"version\":\"1.0.0\""));
        assert!(manifest.contains("\"button.html\""));
        assert!(manifest.contains("\"button.css\""));
    }

    #[test]
    fn package_requires_at_least_one_file() {
        let dir = temp_dir();
        write_file(
            &dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );

        let err = package_component(&dir).unwrap_err();
        assert!(err.contains("no files to package"));
    }
}
