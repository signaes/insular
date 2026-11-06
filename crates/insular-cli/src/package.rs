//! The `insular component package` command.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::output::Output;

/// Structured output for `insular component package`.
#[derive(Serialize)]
struct PackageResult {
    ok: bool,
    name: String,
    version: String,
    version_dir: String,
    files: Vec<String>,
}

/// Run `insular component package [component-dir]`.
pub fn run(
    component_dir: &Path,
    bump: Option<Option<String>>,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if let Err(err) = package_component(component_dir, bump, dry_run, out) {
        out.error(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn package_component(
    component_dir: &Path,
    bump: Option<Option<String>>,
    dry_run: bool,
    out: Output,
) -> Result<(), String> {
    let manifest_path = component_dir.join("manifest.json");
    let manifest_source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| format!("cannot read `{}`: {err}", manifest_path.display()))?;
    let (name, mut version, dependencies) = parse_manifest(&manifest_source)?;

    if let Some(bump_arg) = bump {
        version = resolve_bump_version(component_dir, &version, bump_arg)?;
        if !dry_run {
            let updated_manifest = format!(
                "{{\"name\":{name:?},\"version\":{version:?}{deps}}}",
                deps = dependencies_json(&dependencies)
            );
            std::fs::write(&manifest_path, updated_manifest)
                .map_err(|err| format!("cannot write `{}`: {err}", manifest_path.display()))?;
        }
    }

    let mut files = BTreeMap::new();
    let mut copied = 0;

    let version_dir = component_dir.join("dist").join(format!("v{version}"));
    if !dry_run {
        std::fs::create_dir_all(&version_dir)
            .map_err(|err| format!("cannot create `{}`: {err}", version_dir.display()))?;
    }

    let html_name = format!("{name}.html");
    let css_name = format!("{name}.css");
    let js_name = format!("{name}.js");
    let ts_name = format!("{name}.ts");

    for (source_name, target_name) in [
        (html_name.clone(), html_name.clone()),
        (css_name.clone(), css_name.clone()),
    ] {
        let source = component_dir.join(&source_name);
        if !source.is_file() {
            continue;
        }

        let content = std::fs::read(&source)
            .map_err(|err| format!("cannot read `{}`: {err}", source.display()))?;
        let hash = sha256_hex(&content);

        let target = version_dir.join(&target_name);
        if !dry_run {
            std::fs::write(&target, &content)
                .map_err(|err| format!("cannot write `{}`: {err}", target.display()))?;
        }

        files.insert(target_name, hash);
        copied += 1;
    }

    let ts_source = component_dir.join(&ts_name);
    let js_source = component_dir.join(&js_name);

    if ts_source.is_file() {
        if js_source.is_file() && matches!(out, Output::Text) {
            eprintln!(
                "warning: both `{}` and `{}` exist; using TypeScript",
                ts_source.display(),
                js_source.display()
            );
        }

        let source = std::fs::read_to_string(&ts_source)
            .map_err(|err| format!("cannot read `{}`: {err}", ts_source.display()))?;
        let compiled = insular::ts_compile::compile_typescript_to_javascript(&source, &ts_source)
            .map_err(|err| format!("cannot compile TypeScript: {err}"))?;
        let content = compiled.into_bytes();
        let hash = sha256_hex(&content);

        let target = version_dir.join(&js_name);
        if !dry_run {
            std::fs::write(&target, &content)
                .map_err(|err| format!("cannot write `{}`: {err}", target.display()))?;
        }

        files.insert(js_name.clone(), hash);
        copied += 1;
    } else if js_source.is_file() {
        let content = std::fs::read(&js_source)
            .map_err(|err| format!("cannot read `{}`: {err}", js_source.display()))?;
        let hash = sha256_hex(&content);

        let target = version_dir.join(&js_name);
        if !dry_run {
            std::fs::write(&target, &content)
                .map_err(|err| format!("cannot write `{}`: {err}", target.display()))?;
        }

        files.insert(js_name.clone(), hash);
        copied += 1;
    }

    if copied == 0 {
        return Err(format!(
            "component `{name}` has no files to package (expected one of {html_name}, {css_name}, {js_name}, {ts_name})"
        ));
    }

    let component_hash = compute_component_hash(&files);
    let file_names: Vec<String> = files.keys().cloned().collect();
    let version_manifest = VersionManifest {
        name: name.clone(),
        version: version.clone(),
        hash: component_hash,
        files,
        dependencies,
    };
    let version_manifest_path = version_dir.join("manifest.json");
    if !dry_run {
        std::fs::write(
            &version_manifest_path,
            version_manifest.to_json().into_bytes(),
        )
        .map_err(|err| format!("cannot write `{}`: {err}", version_manifest_path.display()))?;
    }

    let version_dir_string = version_dir.display().to_string();
    let verb = if dry_run { "Would package" } else { "Packaged" };
    out.print(
        &format!(
            "{verb} `{}` version `{}` into `{}`",
            name,
            version,
            version_dir.display()
        ),
        &PackageResult {
            ok: true,
            name: name.clone(),
            version: version.clone(),
            version_dir: version_dir_string,
            files: file_names,
        },
    );
    Ok(())
}

fn resolve_bump_version(
    component_dir: &Path,
    current_version: &str,
    bump_arg: Option<String>,
) -> Result<String, String> {
    let new_version = match bump_arg {
        Some(v) => v,
        None => prompt_for_version(current_version)?,
    };

    if new_version == current_version {
        return Err(format!(
            "bump version `{new_version}` is the same as the current version"
        ));
    }

    let dist_dir = component_dir.join("dist");
    if dist_dir.is_dir() {
        for entry in std::fs::read_dir(&dist_dir)
            .map_err(|err| format!("cannot read `{}`: {err}", dist_dir.display()))?
        {
            let entry = entry.map_err(|err| format!("cannot read dist entry: {err}"))?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if let Some(existing) = name.strip_prefix('v') {
                if existing == new_version {
                    return Err(format!(
                        "version `{new_version}` already exists in `{}`",
                        dist_dir.display()
                    ));
                }
            }
        }
    }

    Ok(new_version)
}

fn prompt_for_version(current_version: &str) -> Result<String, String> {
    use std::io::Write;

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();

    write!(
        stdout,
        "Current version is `{current_version}`. Enter new version: "
    )
    .map_err(|err| format!("cannot write prompt: {err}"))?;
    stdout
        .flush()
        .map_err(|err| format!("cannot flush prompt: {err}"))?;

    let mut input = String::new();
    stdin
        .read_line(&mut input)
        .map_err(|err| format!("cannot read version: {err}"))?;

    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("version cannot be empty".to_string());
    }
    Ok(trimmed.to_string())
}

fn dependencies_json(deps: &[String]) -> String {
    if deps.is_empty() {
        String::new()
    } else {
        let items = deps
            .iter()
            .map(|d| format!("{d:?}"))
            .collect::<Vec<_>>()
            .join(",");
        format!(",\"dependencies\":[{items}]")
    }
}

fn parse_manifest(source: &str) -> Result<(String, String, Vec<String>), String> {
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

    let dependencies = match map.get("dependencies") {
        Some(insular_core::Value::List(list)) => {
            let mut out = Vec::new();
            for (i, item) in list.iter().enumerate() {
                match item {
                    insular_core::Value::Str(s) => out.push(s.to_string()),
                    _ => return Err(format!("dependency at index {i} must be a string")),
                }
            }
            out
        }
        Some(_) => return Err("manifest `dependencies` must be an array".to_string()),
        None => Vec::new(),
    };

    Ok((name, version, dependencies))
}

fn compute_component_hash(files: &BTreeMap<String, String>) -> String {
    let mut hasher = Sha256::new();
    for (name, hash) in files {
        hasher.update(name.as_bytes());
        hasher.update(b":");
        hasher.update(hash.as_bytes());
        hasher.update(b"\n");
    }
    format!("sha256:{}", hex_bytes(&hasher.finalize()))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_bytes(&hasher.finalize())
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

struct VersionManifest {
    name: String,
    version: String,
    hash: String,
    files: BTreeMap<String, String>,
    dependencies: Vec<String>,
}

impl VersionManifest {
    fn to_json(&self) -> String {
        let files = self
            .files
            .iter()
            .map(|(k, v)| format!("{k:?}:{v:?}"))
            .collect::<Vec<_>>()
            .join(",");
        let deps = if self.dependencies.is_empty() {
            String::new()
        } else {
            let items = self
                .dependencies
                .iter()
                .map(|d| format!("{d:?}"))
                .collect::<Vec<_>>()
                .join(",");
            format!(",\"dependencies\":[{items}]")
        };
        format!(
            "{{\"name\":{name:?},\"version\":{version:?},\"hash\":{hash:?},\"files\":{{{files}}}{deps}}}",
            name = self.name,
            version = self.version,
            hash = self.hash,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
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

        package_component(&dir, None, false, Output::Text).unwrap();

        assert!(dir.join("dist/v1.0.0/button.html").is_file());
        assert!(dir.join("dist/v1.0.0/button.css").is_file());
        assert!(!dir.join("dist/v1.0.0/button.js").exists());

        let manifest = std::fs::read_to_string(dir.join("dist/v1.0.0/manifest.json")).unwrap();
        assert!(manifest.contains("\"name\":\"button\""));
        assert!(manifest.contains("\"version\":\"1.0.0\""));
        assert!(manifest.contains("\"hash\":"));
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

        let err = package_component(&dir, None, false, Output::Text).unwrap_err();
        assert!(err.contains("no files to package"));
    }

    #[test]
    fn bump_packages_new_version_and_updates_manifest() {
        let dir = temp_dir();
        write_file(
            &dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button.html", "<button>Hi</button>");

        package_component(&dir, None, false, Output::Text).unwrap();
        package_component(&dir, Some(Some("1.1.0".to_string())), false, Output::Text).unwrap();

        let root_manifest = std::fs::read_to_string(dir.join("manifest.json")).unwrap();
        assert!(root_manifest.contains("\"version\":\"1.1.0\""));
        assert!(dir.join("dist/v1.0.0/button.html").is_file());
        assert!(dir.join("dist/v1.1.0/button.html").is_file());
    }

    #[test]
    fn bump_rejects_current_version() {
        let dir = temp_dir();
        write_file(
            &dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button.html", "<button>Hi</button>");

        let err = package_component(&dir, Some(Some("1.0.0".to_string())), false, Output::Text)
            .unwrap_err();
        assert!(err.contains("same as the current version"));
    }

    #[test]
    fn bump_rejects_existing_version() {
        let dir = temp_dir();
        write_file(
            &dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button.html", "<button>Hi</button>");

        package_component(&dir, None, false, Output::Text).unwrap();
        package_component(&dir, Some(Some("1.1.0".to_string())), false, Output::Text).unwrap();
        let err = package_component(&dir, Some(Some("1.0.0".to_string())), false, Output::Text)
            .unwrap_err();
        assert!(err.contains("already exists"));
    }

    #[test]
    fn packages_typescript_sibling_as_javascript() {
        let dir = temp_dir();
        write_file(
            &dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(&dir, "button.html", "<button>Hi</button>");
        write_file(&dir, "button.ts", "const x: number = 1;");

        package_component(&dir, None, false, Output::Text).unwrap();

        assert!(dir.join("dist/v1.0.0/button.html").is_file());
        assert!(dir.join("dist/v1.0.0/button.js").is_file());
        assert!(!dir.join("dist/v1.0.0/button.ts").exists());

        let js = std::fs::read_to_string(dir.join("dist/v1.0.0/button.js")).unwrap();
        assert!(js.contains("const x = 1"));
        assert!(!js.contains(": number"));
    }
}
