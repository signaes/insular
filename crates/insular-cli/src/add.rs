//! The `insular component add` command.
//!
//! Resolves a component from a URL or local path, verifies file hashes,
//! recursively installs declared dependencies, and updates
//! `insular.lock.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::lock::LockFile;
use crate::output::Output;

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

/// Run `insular component add <url-or-path> [--dir <components-dir>] [--as <name>]`.
pub fn run(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if let Err(err) = add_component(source, components_dir, as_name, dry_run, out) {
        out.error(&err);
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
) -> Result<(), String> {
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

pub(crate) fn install(
    source: &str,
    as_name: Option<&str>,
    parent: Option<&str>,
    lock: &mut LockFile,
    ctx: &mut Context,
    dry_run: bool,
    force: bool,
) -> Result<Resolution, String> {
    let source = Source::parse(source)?;

    if let Some(parent_key) = parent {
        if let Some(entry) = find_existing_by_source(lock, &source, as_name) {
            add_dependent(lock, &entry.key, parent_key);
            return Ok(Resolution {
                name: entry.name,
                version: entry.version,
                source: entry.source,
                written: 0,
                skipped: 0,
                already_installed: true,
                dependencies: Vec::new(),
            });
        }
    }

    if ctx.visited.contains(&source.canonical()) {
        return Err(format!(
            "circular dependency detected at `{}`",
            source.canonical()
        ));
    }

    ctx.visited.push(source.canonical());

    let resolved = resolve_manifests(&source)?;
    let original_name = resolved.name;
    let name = as_name.unwrap_or(&original_name).to_string();
    if let Some(as_name) = as_name {
        validate_as_name(as_name)?;
    }
    let version = resolved.version;
    let component_hash = resolved.component_hash;
    let files = resolved.files;
    let dependencies = resolved.dependencies;
    let key = LockFile::key(&name, &version);

    check_local_collision(ctx.components_dir, &name, lock)?;

    let component_dir = ctx.components_dir.join(&name);
    let version_dir = component_dir.join("dist").join(format!("v{version}"));

    if !dry_run {
        std::fs::create_dir_all(&version_dir)
            .map_err(|err| format!("cannot create `{}`: {err}", version_dir.display()))?;
    }

    let (mut written, mut skipped) = (0, 0);
    for (file_name, expected_hash) in &files {
        let local_path = version_dir.join(file_name);
        if local_path.is_file() {
            let local_content = std::fs::read(&local_path)
                .map_err(|err| format!("cannot read `{}`: {err}", local_path.display()))?;
            if sha256_hex(&local_content) == *expected_hash {
                skipped += 1;
                continue;
            }
            if !force {
                return Err(format!(
                    "version `{version}` of `{name}` already exists locally with a different hash"
                ));
            }
        }

        if dry_run {
            written += 1;
            continue;
        }

        let remote_content = source.fetch_file(&version, file_name)?;
        let actual_hash = sha256_hex(&remote_content);

        if actual_hash != *expected_hash {
            return Err(format!(
                "hash mismatch for `{file_name}`: expected {expected_hash}, got {actual_hash}"
            ));
        }

        std::fs::write(&local_path, &remote_content)
            .map_err(|err| format!("cannot write `{}`: {err}", local_path.display()))?;
        written += 1;
    }

    let computed_hash = compute_component_hash(&files);
    if computed_hash != component_hash {
        return Err(format!(
            "component hash mismatch for `{name}@{version}`: expected {component_hash}, got {computed_hash}"
        ));
    }

    let root_manifest_path = component_dir.join("manifest.json");
    let root_manifest = format!(
        "{{\"name\":{original_name:?},\"version\":{version:?}{deps}}}",
        deps = dependencies_json(&dependencies)
    );

    let version_manifest = VersionManifest {
        name: original_name.clone(),
        version: version.clone(),
        hash: component_hash.clone(),
        files: files.clone(),
        dependencies: dependencies.clone(),
    };
    let version_manifest_path = version_dir.join("manifest.json");

    if !dry_run {
        std::fs::write(&root_manifest_path, root_manifest)
            .map_err(|err| format!("cannot write `{}`: {err}", root_manifest_path.display()))?;
        std::fs::write(
            &version_manifest_path,
            version_manifest.to_json().into_bytes(),
        )
        .map_err(|err| format!("cannot write `{}`: {err}", version_manifest_path.display()))?;
    }

    let mut dep_resolutions = Vec::new();
    for dep_url in &dependencies {
        let dep = install(dep_url, None, Some(&key), lock, ctx, dry_run, force)?;
        dep_resolutions.push(dep);
    }

    ctx.visited.pop();

    let mut dependents = lock
        .components
        .get(&key)
        .map(|e| e.dependents.clone())
        .unwrap_or_default();
    if let Some(parent_key) = parent {
        if !dependents.contains(&parent_key.to_string()) {
            dependents.push(parent_key.to_string());
        }
    }

    let dep_keys = dep_resolutions
        .iter()
        .map(|d| LockFile::key(&d.name, &d.version))
        .collect::<Vec<_>>();

    lock.add_component(
        &name,
        &version,
        &source.canonical(),
        &component_hash,
        &dependents,
        &dep_keys,
    );

    Ok(Resolution {
        name,
        version,
        source: source.canonical(),
        written,
        skipped,
        already_installed: false,
        dependencies: dep_resolutions,
    })
}

pub(crate) fn validate_as_name(name: &str) -> Result<(), String> {
    insular_core::template::analyze::validate_tag_name(name)
        .map_err(|message| format!("invalid `--as` name `{name}`: {message}"))
}

fn check_local_collision(components_dir: &Path, name: &str, lock: &LockFile) -> Result<(), String> {
    let component_dir = components_dir.join(name);
    if !component_dir.join("manifest.json").is_file() {
        return Ok(());
    }

    let is_third_party = lock.components.values().any(|entry| entry.name == name);
    if is_third_party {
        return Ok(());
    }

    Err(format!(
        "component `{name}` already exists locally in `{}`; rename or remove it before adding a remote component with the same name",
        component_dir.display()
    ))
}

fn find_existing_by_source(
    lock: &LockFile,
    source: &Source,
    as_name: Option<&str>,
) -> Option<ExistingEntry> {
    lock.components.values().find_map(|entry| {
        let source_matches = entry.source == source.canonical();
        let name_matches = as_name.is_none_or(|name| entry.name == name);
        if source_matches && name_matches {
            Some(ExistingEntry {
                key: LockFile::key(&entry.name, &entry.version),
                name: entry.name.clone(),
                version: entry.version.clone(),
                source: entry.source.clone(),
            })
        } else {
            None
        }
    })
}

struct ExistingEntry {
    key: String,
    name: String,
    version: String,
    source: String,
}

fn add_dependent(lock: &mut LockFile, key: &str, parent_key: &str) {
    if let Some(entry) = lock.components.get_mut(key) {
        if !entry.dependents.contains(&parent_key.to_string()) {
            entry.dependents.push(parent_key.to_string());
        }
    }
}

fn print_tree(resolution: &Resolution, prefix: &str, out: Output) {
    let status = if resolution.already_installed {
        " (already installed)"
    } else if resolution.written == 0 && resolution.skipped > 0 {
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

pub(crate) struct ResolvedManifest {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) component_hash: String,
    pub(crate) files: BTreeMap<String, String>,
    pub(crate) dependencies: Vec<String>,
}

pub(crate) struct Source {
    kind: SourceKind,
    base: String,
    version: Option<String>,
}

pub(crate) enum SourceKind {
    Url,
    Path,
}

impl Source {
    pub(crate) fn parse(input: &str) -> Result<Self, String> {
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

    pub(crate) fn canonical(&self) -> String {
        match &self.version {
            Some(v) => format!("{}/v{v}", self.base),
            None => self.base.clone(),
        }
    }

    pub(crate) fn base(&self) -> &str {
        &self.base
    }

    pub(crate) fn fetch_file(&self, version: &str, file_name: &str) -> Result<Vec<u8>, String> {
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

    /// Fetch a root-level development file (`<name>.html`, `<name>.css`, …).
    /// Returns `Ok(None)` when the file is missing (404 for URLs, not-found for
    /// local paths) so callers can treat optional files as absent.
    pub(crate) fn fetch_root_file(&self, file_name: &str) -> Result<Option<Vec<u8>>, String> {
        match self.kind {
            SourceKind::Url => {
                let url = format!("{}/{file_name}", self.base);
                match ureq::get(&url).call() {
                    Ok(response) => {
                        let mut bytes = Vec::new();
                        response
                            .into_reader()
                            .read_to_end(&mut bytes)
                            .map_err(|err| format!("cannot read response from `{url}`: {err}"))?;
                        Ok(Some(bytes))
                    }
                    Err(ureq::Error::Status(404, _)) => Ok(None),
                    Err(err) => Err(format!("cannot fetch `{url}`: {err}")),
                }
            }
            SourceKind::Path => {
                let path = PathBuf::from(&self.base).join(file_name);
                match std::fs::read(&path) {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(err) => Err(format!("cannot read `{}`: {err}", path.display())),
                }
            }
        }
    }

    pub(crate) fn root_manifest(&self) -> Result<String, String> {
        match self.kind {
            SourceKind::Url => fetch_text(&format!("{}/manifest.json", self.base)),
            SourceKind::Path => {
                let path = PathBuf::from(&self.base).join("manifest.json");
                std::fs::read_to_string(&path)
                    .map_err(|err| format!("cannot read `{}`: {err}", path.display()))
            }
        }
    }

    pub(crate) fn version_manifest(&self, version: &str) -> Result<String, String> {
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

pub(crate) fn split_version_path(raw: &str) -> Result<(String, Option<String>), String> {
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

pub(crate) fn resolve_manifests(source: &Source) -> Result<ResolvedManifest, String> {
    let version = match &source.version {
        Some(v) => v.clone(),
        None => {
            let root_source = source.root_manifest()?;
            let (_, default_version, _) = parse_manifest(&root_source)?;
            default_version
        }
    };

    let version_source = source.version_manifest(&version)?;
    let resolved = parse_version_manifest(&version_source)?;

    if resolved.version != version {
        return Err(format!(
            "version manifest claims version `{}` but requested `{version}`",
            resolved.version
        ));
    }

    Ok(resolved)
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

pub(crate) fn parse_manifest(source: &str) -> Result<(String, String, Vec<String>), String> {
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

pub(crate) fn parse_version_manifest(source: &str) -> Result<ResolvedManifest, String> {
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

    let component_hash = match map.get("hash") {
        Some(insular_core::Value::Str(s)) => s.to_string(),
        Some(_) => return Err("manifest `hash` must be a string".to_string()),
        None => return Err("manifest is missing `hash`".to_string()),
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

    Ok(ResolvedManifest {
        name,
        version,
        component_hash,
        files,
        dependencies,
    })
}

pub(crate) fn compute_component_hash(files: &BTreeMap<String, String>) -> String {
    let mut hasher = Sha256::new();
    for (name, hash) in files {
        hasher.update(name.as_bytes());
        hasher.update(b":");
        hasher.update(hash.as_bytes());
        hasher.update(b"\n");
    }
    format!("sha256:{}", sha256_hex(&hasher.finalize()))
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

    fn hash_of(content: &str) -> String {
        sha256_hex(content.as_bytes())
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

        let files_hash = hash_of("");
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            None,
            false,
            Output::Text,
        )
        .unwrap();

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
        assert!(components_dir.join("insular.lock.json").is_file());
    }

    #[test]
    fn skips_when_local_hash_matches() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        let files_hash = hash_of("");
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            None,
            false,
            Output::Text,
        )
        .unwrap();
        add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            None,
            false,
            Output::Text,
        )
        .unwrap();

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

        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"0000000000000000000000000000000000000000000000000000000000000000"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        let err = add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            None,
            false,
            Output::Text,
        )
        .unwrap_err();
        assert!(err.contains("hash mismatch"));
    }

    #[test]
    fn errors_on_local_name_collision() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        write_file(
            &components_dir,
            "button/manifest.json",
            r#"{"name":"button","version":"0.0.1"}"#,
        );

        let files_hash = hash_of("");
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        let err = add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            None,
            false,
            Output::Text,
        )
        .unwrap_err();
        assert!(err.contains("already exists locally"));
    }

    #[test]
    fn resolves_transitive_dependency() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        let icon_files_hash = hash_of("<i></i>");
        let icon_component_hash = compute_component_hash(&BTreeMap::from([(
            "icon.html".to_string(),
            icon_files_hash.clone(),
        )]));
        write_file(
            &registry,
            "icon/manifest.json",
            r#"{"name":"icon","version":"1.0.0"}"#,
        );
        write_file(
            &registry,
            "icon/dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"icon","version":"1.0.0","hash":"{icon_component_hash}","files":{{"icon.html":"{icon_files_hash}"}}}}"#
            ),
        );
        write_file(&registry, "icon/dist/v1.0.0/icon.html", "<i></i>");

        let button_files_hash = hash_of("<button></button>");
        let button_component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            button_files_hash.clone(),
        )]));
        write_file(
            &registry,
            "button/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","dependencies":["{icon_url}"]}}"#,
                icon_url = registry.join("icon").to_string_lossy()
            ),
        );
        write_file(
            &registry,
            "button/dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{button_component_hash}","files":{{"button.html":"{button_files_hash}"}},"dependencies":["{icon_url}"]}}"#,
                icon_url = registry.join("icon").to_string_lossy()
            ),
        );
        write_file(
            &registry,
            "button/dist/v1.0.0/button.html",
            "<button></button>",
        );

        add_component(
            &registry.join("button").to_string_lossy(),
            &components_dir,
            None,
            false,
            Output::Text,
        )
        .unwrap();

        assert!(
            components_dir
                .join("button/dist/v1.0.0/button.html")
                .is_file()
        );
        assert!(components_dir.join("icon/dist/v1.0.0/icon.html").is_file());

        let lock = LockFile::load(&components_dir.join("insular.lock.json")).unwrap();
        assert!(lock.components.contains_key("button@1.0.0"));
        assert!(lock.components.contains_key("icon@1.0.0"));
        assert_eq!(
            lock.graph.get("button@1.0.0"),
            Some(&vec!["icon@1.0.0".to_string()])
        );
    }

    #[test]
    fn detects_circular_dependency() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        let hash_a =
            compute_component_hash(&BTreeMap::from([("a.html".to_string(), hash_of("a"))]));
        let hash_b =
            compute_component_hash(&BTreeMap::from([("b.html".to_string(), hash_of("b"))]));

        let a_url = registry.join("a").to_string_lossy().to_string();
        let b_url = registry.join("b").to_string_lossy().to_string();

        write_file(
            &registry,
            "a/manifest.json",
            &format!(r#"{{"name":"a","version":"1.0.0","dependencies":["{b_url}"]}}"#),
        );
        write_file(
            &registry,
            "a/dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"a","version":"1.0.0","hash":"{hash_a}","files":{{"a.html":"{}"}},"dependencies":["{b_url}"]}}"#,
                hash_of("a")
            ),
        );
        write_file(&registry, "a/dist/v1.0.0/a.html", "a");

        write_file(
            &registry,
            "b/manifest.json",
            &format!(r#"{{"name":"b","version":"1.0.0","dependencies":["{a_url}"]}}"#),
        );
        write_file(
            &registry,
            "b/dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"b","version":"1.0.0","hash":"{hash_b}","files":{{"b.html":"{}"}},"dependencies":["{a_url}"]}}"#,
                hash_of("b")
            ),
        );
        write_file(&registry, "b/dist/v1.0.0/b.html", "b");

        let err = add_component(&a_url, &components_dir, None, false, Output::Text).unwrap_err();
        assert!(err.contains("circular dependency"));
    }

    #[test]
    fn installs_component_with_as_name() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        let files_hash = hash_of("");
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            Some("shadcn-button"),
            false,
            Output::Text,
        )
        .unwrap();

        assert!(components_dir.join("shadcn-button/manifest.json").is_file());
        assert!(
            components_dir
                .join("shadcn-button/dist/v1.0.0/button.html")
                .is_file()
        );
        assert!(!components_dir.join("button").exists());

        let manifest =
            std::fs::read_to_string(components_dir.join("shadcn-button/manifest.json")).unwrap();
        assert!(manifest.contains("\"name\":\"button\""));

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("shadcn-button@1.0.0"));
    }

    #[test]
    fn add_as_rejects_invalid_name() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        let files_hash = hash_of("");
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");

        let err = add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            Some("button/collides"),
            false,
            Output::Text,
        )
        .unwrap_err();

        assert!(err.contains("invalid `--as` name"));
    }

    #[test]
    fn add_as_rejects_existing_local_directory() {
        let source_dir = temp_dir();
        let components_dir = temp_dir();

        let files_hash = hash_of("");
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            &source_dir,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        write_file(
            &source_dir,
            "dist/v1.0.0/manifest.json",
            &format!(
                r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(&source_dir, "dist/v1.0.0/button.html", "");
        std::fs::create_dir_all(components_dir.join("shadcn-button")).unwrap();
        write_file(&components_dir.join("shadcn-button"), "manifest.json", "{}");

        let err = add_component(
            &source_dir.to_string_lossy(),
            &components_dir,
            Some("shadcn-button"),
            false,
            Output::Text,
        )
        .unwrap_err();

        assert!(err.contains("already exists locally"));
    }
}
