//! The `insular add` command.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sha2::{Digest, Sha256};

/// Run `insular add <url-or-path> [--dir <components-dir>]`.
pub fn run(source: &str, components_dir: Option<&Path>) -> ExitCode {
    let components_dir = components_dir.unwrap_or_else(|| Path::new("components"));

    if let Err(err) = add_component(source, components_dir) {
        eprintln!("error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn add_component(source: &str, components_dir: &Path) -> Result<(), String> {
    let source = Source::parse(source)?;

    let (name, version, files) = resolve_manifests(&source)?;

    let component_dir = components_dir.join(&name);
    std::fs::create_dir_all(&component_dir)
        .map_err(|err| format!("cannot create `{}`: {err}", component_dir.display()))?;

    let version_dir = component_dir.join("dist").join(format!("v{version}"));
    std::fs::create_dir_all(&version_dir)
        .map_err(|err| format!("cannot create `{}`: {err}", version_dir.display()))?;

    let mut skipped = 0;
    let mut written = 0;

    for (file_name, expected_hash) in &files {
        let remote_content = source.fetch_file(&version, file_name)?;
        let actual_hash = sha256_hex(&remote_content);

        if actual_hash != *expected_hash {
            return Err(format!(
                "hash mismatch for `{file_name}`: expected {expected_hash}, got {actual_hash}"
            ));
        }

        let local_path = version_dir.join(file_name);
        if local_path.is_file() {
            let local_content = std::fs::read(&local_path)
                .map_err(|err| format!("cannot read `{}`: {err}", local_path.display()))?;
            if sha256_hex(&local_content) == *expected_hash {
                skipped += 1;
                continue;
            }
            return Err(format!(
                "version `{version}` of `{name}` already exists locally with a different hash"
            ));
        }

        std::fs::write(&local_path, &remote_content)
            .map_err(|err| format!("cannot write `{}`: {err}", local_path.display()))?;
        written += 1;
    }

    let root_manifest_path = component_dir.join("manifest.json");
    let root_manifest = format!("{{\"name\":{name:?},\"version\":{version:?}}}");
    std::fs::write(&root_manifest_path, root_manifest)
        .map_err(|err| format!("cannot write `{}`: {err}", root_manifest_path.display()))?;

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
        "Added `{name}` version `{version}` to `{}` (written {written}, skipped {skipped})",
        component_dir.display()
    );
    Ok(())
}

struct Source {
    kind: SourceKind,
    base: String,
    version: Option<String>,
}

enum SourceKind {
    Url,
    Path,
}

impl Source {
    fn parse(input: &str) -> Result<Self, String> {
        let (kind, raw) = if input.starts_with("http://") || input.starts_with("https://") {
            (SourceKind::Url, trim_trailing_slash(input).to_string())
        } else {
            (SourceKind::Path, input.to_string())
        };

        let (base, version) = split_version_path(&raw)?;
        Ok(Self {
            kind,
            base,
            version,
        })
    }

    fn fetch_file(&self, version: &str, file_name: &str) -> Result<Vec<u8>, String> {
        match self.kind {
            SourceKind::Url => {
                let url = format!("{}/v{version}/{file_name}", self.base);
                fetch_url(&url)
            }
            SourceKind::Path => {
                let base = PathBuf::from(&self.base);
                let path = base
                    .join("dist")
                    .join(format!("v{version}"))
                    .join(file_name);
                std::fs::read(&path)
                    .map_err(|err| format!("cannot read `{}`: {err}", path.display()))
            }
        }
    }

    fn root_manifest(&self) -> Result<String, String> {
        match self.kind {
            SourceKind::Url => fetch_text(&format!("{}/manifest.json", self.base)),
            SourceKind::Path => {
                let path = PathBuf::from(&self.base).join("manifest.json");
                std::fs::read_to_string(&path)
                    .map_err(|err| format!("cannot read `{}`: {err}", path.display()))
            }
        }
    }

    fn version_manifest(&self, version: &str) -> Result<String, String> {
        match self.kind {
            SourceKind::Url => fetch_text(&format!("{}/v{version}/manifest.json", self.base)),
            SourceKind::Path => {
                let path = PathBuf::from(&self.base)
                    .join("dist")
                    .join(format!("v{version}"))
                    .join("manifest.json");
                std::fs::read_to_string(&path)
                    .map_err(|err| format!("cannot read `{}`: {err}", path.display()))
            }
        }
    }
}

fn trim_trailing_slash(s: &str) -> &str {
    s.trim_end_matches('/')
}

fn split_version_path(raw: &str) -> Result<(String, Option<String>), String> {
    let trimmed = trim_trailing_slash(raw);
    if let Some(prefix) = trimmed.strip_suffix("/dist") {
        return Ok((prefix.to_string(), None));
    }

    let path = PathBuf::from(trimmed);
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();

    if file_name.starts_with('v')
        && file_name.len() > 1
        && file_name[1..]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
    {
        let base = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| ".".to_string());
        return Ok((base, Some(file_name[1..].to_string())));
    }

    Ok((trimmed.to_string(), None))
}

fn resolve_manifests(
    source: &Source,
) -> Result<(String, String, BTreeMap<String, String>), String> {
    let version = match &source.version {
        Some(v) => v.clone(),
        None => {
            let root_source = source.root_manifest()?;
            let (_, default_version) = parse_manifest(&root_source)?;
            default_version
        }
    };

    let version_source = source.version_manifest(&version)?;
    let (name, manifest_version, files) = parse_version_manifest(&version_source)?;

    if manifest_version != version {
        return Err(format!(
            "version manifest claims version `{manifest_version}` but requested `{version}`"
        ));
    }

    Ok((name, version, files))
}

fn fetch_text(url: &str) -> Result<String, String> {
    let response = ureq::get(url)
        .call()
        .map_err(|err| format!("cannot fetch `{url}`: {err}"))?;
    response
        .into_string()
        .map_err(|err| format!("cannot read response from `{url}`: {err}"))
}

fn fetch_url(url: &str) -> Result<Vec<u8>, String> {
    let response = ureq::get(url)
        .call()
        .map_err(|err| format!("cannot fetch `{url}`: {err}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|err| format!("cannot read response from `{url}`: {err}"))?;
    Ok(bytes)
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

fn parse_version_manifest(
    source: &str,
) -> Result<(String, String, BTreeMap<String, String>), String> {
    let value = insular_core::json::decode(source).map_err(|err| err.to_string())?;
    let insular_core::Value::Map(map) = value else {
        return Err("version manifest must be a JSON object".to_string());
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

    let files = match map.get("files") {
        Some(insular_core::Value::Map(files)) => {
            let mut out = BTreeMap::new();
            for (k, v) in files {
                match v {
                    insular_core::Value::Str(s) => {
                        out.insert(k.clone(), s.to_string());
                    }
                    _ => return Err(format!("hash for `{k}` must be a string")),
                }
            }
            out
        }
        Some(_) => return Err("manifest `files` must be an object".to_string()),
        None => return Err("manifest is missing `files`".to_string()),
    };

    Ok((name, version, files))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_add_{n}"));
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
    fn split_version_path_detects_version_suffix() {
        let (base, version) = split_version_path("./components/button/v1.0.0").unwrap();
        assert_eq!(base, "./components/button");
        assert_eq!(version, Some("1.0.0".to_string()));
    }

    #[test]
    fn split_version_path_treats_dist_as_root() {
        let (base, version) = split_version_path("./components/button/dist").unwrap();
        assert_eq!(base, "./components/button");
        assert_eq!(version, None);
    }

    #[test]
    fn adds_component_from_local_path() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            r#"{"name":"button","version":"1.0.0","files":{"button.html":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"}}"#,
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        add_component(&source_dir.to_string_lossy(), &components_dir).unwrap();

        assert!(components_dir.join("button/manifest.json").is_file());
        assert!(
            components_dir
                .join("button/dist/v1.0.0/button.html")
                .is_file()
        );
        assert!(
            components_dir
                .join("button/dist/v1.0.0/manifest.json")
                .is_file()
        );
    }

    #[test]
    fn skips_when_local_hash_matches() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            r#"{"name":"button","version":"1.0.0","files":{"button.html":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"}}"#,
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        add_component(&source_dir.to_string_lossy(), &components_dir).unwrap();
        add_component(&source_dir.to_string_lossy(), &components_dir).unwrap();

        // Still only one file, no corruption from overwrite.
        assert!(
            components_dir
                .join("button/dist/v1.0.0/button.html")
                .is_file()
        );
    }

    #[test]
    fn errors_when_hash_mismatches() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            r#"{"name":"button","version":"1.0.0","files":{"button.html":"0000000000000000000000000000000000000000000000000000000000000000"}}"#,
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        let err = add_component(&source_dir.to_string_lossy(), &components_dir).unwrap_err();
        assert!(err.contains("hash mismatch"));
    }
}
