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

    if let Some(parent_key) = parent
        && let Some(entry) = find_existing_by_source(lock, &source, as_name)
    {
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

    if ctx.visited.contains(&source.canonical()) {
        return Err(format!(
            "circular dependency detected at `{}`",
            source.canonical()
        ));
    }

    ctx.visited.push(source.canonical());

    let resolved_source = source.resolve()?;
    let resolved = resolve_manifests(&resolved_source)?;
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

        let remote_content = resolved_source.fetch_file(&version, file_name)?;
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
    if let Some(parent_key) = parent
        && !dependents.contains(&parent_key.to_string())
    {
        dependents.push(parent_key.to_string());
    }

    let dep_keys = dep_resolutions
        .iter()
        .map(|d| LockFile::key(&d.name, &d.version))
        .collect::<Vec<_>>();

    let (lock_source, lock_revision) = lock_source_and_revision(&source, &resolved_source);
    lock.add_component(
        &name,
        &version,
        &lock_source,
        &component_hash,
        &dependents,
        &dep_keys,
        lock_revision.as_deref(),
    );

    Ok(Resolution {
        name,
        version,
        source: lock_source,
        written,
        skipped,
        already_installed: false,
        dependencies: dep_resolutions,
    })
}

fn lock_source_and_revision(
    source: &Source,
    resolved: &ResolvedSource,
) -> (String, Option<String>) {
    if let Some(sha) = resolved.git_sha() {
        (source.canonical_with_revision(sha), Some(sha.to_string()))
    } else {
        (source.canonical(), None)
    }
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
    if let Some(entry) = lock.components.get_mut(key)
        && !entry.dependents.contains(&parent_key.to_string())
    {
        entry.dependents.push(parent_key.to_string());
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

/// A component source as specified by the user or a lockfile entry.
///
/// URLs, local paths, and git repositories are all represented here. A git
/// source is first parsed into this spec and then materialized into a
/// temporary directory by [`Source::resolve`].
pub(crate) enum Source {
    /// A plain HTTP(S) component registry URL.
    Url {
        /// Base URL with no version suffix.
        base: String,

        /// Optional version pinned via `/v<version>`.
        version: Option<String>,
    },

    /// A local directory containing a versioned component.
    Path {
        /// Base path with no version suffix.
        base: String,

        /// Optional version pinned via `/v<version>`.
        version: Option<String>,
    },

    /// A git repository URL plus optional path and ref.
    Git(crate::git::GitSource),
}

/// A source that has been resolved to a local filesystem tree or a live URL.
///
/// For git sources this holds the temporary clone directory and the metadata
/// needed to write the lockfile entry.
pub(crate) struct ResolvedSource {
    kind: ResolvedSourceKind,
    version: Option<String>,
    repo_path: Option<String>,
    git_sha: Option<String>,
}

enum ResolvedSourceKind {
    Path(PathBuf),
    TempPath(TempDir),
    Url(String),
}

/// A temporary directory that removes itself on drop.
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Result<Self, String> {
        static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("insular_git_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&path).map_err(|err| {
            format!(
                "cannot create temporary directory `{}`: {err}",
                path.display()
            )
        })?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

impl Source {
    pub(crate) fn parse(input: &str) -> Result<Self, String> {
        if crate::git::is_git_url(input) {
            let source = crate::git::parse_git_url(input)?;
            return Ok(Self::Git(source));
        }

        let (kind, raw) = if input.starts_with("http://") || input.starts_with("https://") {
            (
                Source::Url {
                    base: String::new(),
                    version: None,
                },
                trim_trailing_slash(input).to_string(),
            )
        } else {
            (
                Source::Path {
                    base: String::new(),
                    version: None,
                },
                input.to_string(),
            )
        };

        let (base, version) = split_version_path(&raw)?;
        Ok(match kind {
            Source::Url { .. } => Source::Url { base, version },
            Source::Path { .. } => Source::Path { base, version },
            Source::Git(_) => unreachable!(),
        })
    }

    /// Canonical form used for duplicate detection and lockfile storage.
    ///
    /// For git sources this does **not** include the resolved SHA; use
    /// [`Source::canonical_with_revision`] when the SHA is known.
    pub(crate) fn canonical(&self) -> String {
        match self {
            Self::Url { base, version } | Self::Path { base, version } => match version {
                Some(v) => format!("{base}/v{v}"),
                None => base.clone(),
            },
            Self::Git(git) => git.canonical(),
        }
    }

    /// Canonical form including the resolved SHA for git sources.
    pub(crate) fn canonical_with_revision(&self, sha: &str) -> String {
        match self {
            Self::Git(git) => git.canonical_with_revision(sha),
            _ => self.canonical(),
        }
    }

    /// Return the base URL or path, excluding any version suffix.
    pub(crate) fn base(&self) -> &str {
        match self {
            Self::Url { base, .. } | Self::Path { base, .. } => base,
            Self::Git(git) => &git.url,
        }
    }

    /// Materialize the source to a local tree.
    ///
    /// For git sources this clones the repository into a temporary directory
    /// and resolves the commit SHA. For URL and path sources this is a no-op
    /// conversion.
    pub(crate) fn resolve(&self) -> Result<ResolvedSource, String> {
        match self {
            Self::Url { base, version } => Ok(ResolvedSource {
                kind: ResolvedSourceKind::Url(base.clone()),
                version: version.clone(),
                repo_path: None,
                git_sha: None,
            }),
            Self::Path { base, version } => Ok(ResolvedSource {
                kind: ResolvedSourceKind::Path(PathBuf::from(base)),
                version: version.clone(),
                repo_path: None,
                git_sha: None,
            }),
            Self::Git(git) => {
                let temp_dir = TempDir::new()?;
                let ref_spec = match &git.ref_spec {
                    crate::git::GitRef::Default => {
                        let branch = crate::git::resolve_default_branch(&git.url)?;
                        crate::git::GitRef::Branch(branch)
                    }
                    other => other.clone(),
                };
                let sha = crate::git::clone_repo(&git.url, &ref_spec, temp_dir.path())?;

                if let Some(repo_path) = &git.repo_path {
                    let component_path = temp_dir.path().join(repo_path);
                    if !component_path.is_dir() {
                        return Err(format!(
                            "git path `{}` does not exist in repository `{}`",
                            component_path.display(),
                            git.url
                        ));
                    }
                }

                Ok(ResolvedSource {
                    kind: ResolvedSourceKind::TempPath(temp_dir),
                    version: None,
                    repo_path: git.repo_path.clone(),
                    git_sha: Some(sha),
                })
            }
        }
    }

    /// Return a new source with the git ref replaced.
    ///
    /// Has no effect on URL or path sources.
    pub(crate) fn with_git_ref(self, ref_spec: crate::git::GitRef) -> Self {
        match self {
            Self::Git(mut git) => {
                git.ref_spec = ref_spec;
                Self::Git(git)
            }
            other => other,
        }
    }
}

impl ResolvedSource {
    fn base_path(&self) -> Result<PathBuf, String> {
        match &self.kind {
            ResolvedSourceKind::Path(path) => Ok(path.clone()),
            ResolvedSourceKind::TempPath(temp) => Ok(temp.path().to_path_buf()),
            ResolvedSourceKind::Url(_) => Err("expected a local path".to_string()),
        }
    }

    fn component_path(&self) -> Result<PathBuf, String> {
        let mut path = self.base_path()?;
        if let Some(repo_path) = &self.repo_path {
            path.push(repo_path);
        }
        Ok(path)
    }

    pub(crate) fn fetch_file(&self, version: &str, file_name: &str) -> Result<Vec<u8>, String> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => {
                let url = format!("{base}/v{version}/{file_name}");
                fetch_url(&url)
            }
            _ => {
                let path = self
                    .component_path()?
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
        match &self.kind {
            ResolvedSourceKind::Url(base) => {
                let url = format!("{base}/{file_name}");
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
            _ => {
                let path = self.component_path()?.join(file_name);
                match std::fs::read(&path) {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(err) => Err(format!("cannot read `{}`: {err}", path.display())),
                }
            }
        }
    }

    pub(crate) fn root_manifest(&self) -> Result<String, String> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => fetch_text(&format!("{base}/manifest.json")),
            _ => {
                let path = self.component_path()?.join("manifest.json");
                std::fs::read_to_string(&path)
                    .map_err(|err| format!("cannot read `{}`: {err}", path.display()))
            }
        }
    }

    pub(crate) fn version_manifest(&self, version: &str) -> Result<String, String> {
        match &self.kind {
            ResolvedSourceKind::Url(base) => {
                fetch_text(&format!("{base}/v{version}/manifest.json"))
            }
            _ => {
                let path = self
                    .component_path()?
                    .join("dist")
                    .join(format!("v{version}"))
                    .join("manifest.json");
                std::fs::read_to_string(&path)
                    .map_err(|err| format!("cannot read `{}`: {err}", path.display()))
            }
        }
    }

    /// Return the resolved git SHA if this source came from a git repository.
    pub(crate) fn git_sha(&self) -> Option<&str> {
        self.git_sha.as_deref()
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

pub(crate) fn resolve_manifests(source: &ResolvedSource) -> Result<ResolvedManifest, String> {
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
pub(crate) mod tests {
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

    pub(crate) fn write_file(dir: &Path, name: &str, content: &str) {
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

    fn git_repo(name: &str) -> (PathBuf, String) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_git_test_{name}_{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        crate::git::run_git(&["init"], Some(&dir)).unwrap();
        crate::git::run_git(&["config", "user.email", "test@example.com"], Some(&dir)).unwrap();
        crate::git::run_git(&["config", "user.name", "Test"], Some(&dir)).unwrap();

        let url = format!("git+{}", dir.display());
        (dir, url)
    }

    fn commit_component(repo_dir: &Path, version: &str, html_content: &str, root_version: &str) {
        let files_hash = hash_of(html_content);
        let component_hash = compute_component_hash(&BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        write_file(
            repo_dir,
            "manifest.json",
            &format!(r#"{{"name":"button","version":"{root_version}"}}"#),
        );
        write_file(
            repo_dir,
            &format!("dist/v{version}/manifest.json"),
            &format!(
                r#"{{"name":"button","version":"{version}","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(
            repo_dir,
            &format!("dist/v{version}/button.html"),
            html_content,
        );

        crate::git::run_git(&["add", "."], Some(repo_dir)).unwrap();
        crate::git::run_git(
            &["commit", "-m", &format!("add v{version}")],
            Some(repo_dir),
        )
        .unwrap();
    }

    fn commit_root_files(repo_dir: &Path) {
        write_file(repo_dir, "button.html", "<button>Click me</button>");
        write_file(repo_dir, "button.css", "button { color: red; }");
        write_file(repo_dir, "button.ts", "export function init() {}");

        crate::git::run_git(&["add", "."], Some(repo_dir)).unwrap();
        crate::git::run_git(&["commit", "-m", "root files"], Some(repo_dir)).unwrap();
    }

    #[test]
    fn adds_component_from_git_repo_default_branch() {
        let (repo_dir, url) = git_repo("add_default");
        let components_dir = temp_dir();

        commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");

        add_component(&url, &components_dir, None, false, Output::Text).unwrap();

        assert!(components_dir.join("button/manifest.json").is_file());
        assert!(
            components_dir
                .join("button/dist/v1.0.0/button.html")
                .is_file()
        );

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        let entry = lock.components.get("button@1.0.0").unwrap();
        assert!(entry.source.starts_with(&url));
        assert!(entry.source.contains('#'));
        assert!(entry.revision.as_ref().unwrap().len() >= 7);
    }

    #[test]
    fn adds_component_from_git_repo_with_tag() {
        let (repo_dir, url) = git_repo("add_tag");
        let components_dir = temp_dir();

        commit_component(&repo_dir, "1.0.0", "<button>v1</button>", "1.0.0");
        crate::git::run_git(&["tag", "v1.0.0"], Some(&repo_dir)).unwrap();
        commit_component(&repo_dir, "2.0.0", "<button>v2</button>", "2.0.0");

        let source = format!("{url}?tag=v1.0.0");
        add_component(&source, &components_dir, None, false, Output::Text).unwrap();

        let content =
            std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/button.html")).unwrap();
        assert_eq!(content, "<button>v1</button>");
        assert!(!components_dir.join("button/dist/v2.0.0").exists());
    }

    #[test]
    fn adds_component_from_git_repo_with_path() {
        let (repo_dir, url) = git_repo("add_path");
        let components_dir = temp_dir();

        commit_component(
            &repo_dir.join("components/button"),
            "1.0.0",
            "<button></button>",
            "1.0.0",
        );

        let source = format!("{url}?path=components/button");
        add_component(&source, &components_dir, None, false, Output::Text).unwrap();

        assert!(components_dir.join("button/manifest.json").is_file());
        assert!(
            components_dir
                .join("button/dist/v1.0.0/button.html")
                .is_file()
        );
    }

    #[test]
    fn clones_component_from_git_repo() {
        let (repo_dir, url) = git_repo("clone");
        let components_dir = temp_dir();

        commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
        commit_root_files(&repo_dir);

        let code = crate::clone::run(&url, &components_dir, None, false, Output::Text);
        assert_eq!(code, std::process::ExitCode::SUCCESS);

        assert!(components_dir.join("button/button.html").is_file());
        assert!(components_dir.join("button/button.css").is_file());
        assert!(components_dir.join("button/button.ts").is_file());
        assert!(!components_dir.join("button/manifest.json").exists());
    }
}
