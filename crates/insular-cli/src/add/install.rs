//! Recursive installation of a resolved component and its dependencies.

use crate::error::CliError;
use crate::lock::{LockEntry, LockFile};
use crate::manifest::{Manifest, VersionManifest};

use super::lock::{
    add_dependent, check_local_collision, find_parent_install, lock_source_and_revision,
    validate_as_name,
};
use super::resolve::resolve_manifests;
use super::source::Source;
use super::verify::{compute_component_hash, local_file_matches, sha256_hex};
use super::{Context, Resolution};

pub(crate) fn install(
    source: &str,
    as_name: Option<&str>,
    parent: Option<&str>,
    lock: &mut LockFile,
    ctx: &mut Context,
    dry_run: bool,
    force: bool,
) -> Result<Resolution, CliError> {
    let source = Source::parse(source)?;

    if let Some((parent_key, entry)) = find_parent_install(parent, lock, &source, as_name) {
        add_dependent(lock, &entry.key, &parent_key);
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
        return Err(CliError::message(format!(
            "circular dependency detected at `{}`",
            source.canonical()
        )));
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
    let component_hash = resolved.hash;
    let files = resolved.files;
    let dependencies = resolved.dependencies;
    let key = LockFile::key(&name, &version);

    check_local_collision(ctx.components_dir, &name, lock)?;

    let component_dir = ctx.components_dir.join(&name);
    let version_dir = component_dir.join("dist").join(format!("v{version}"));

    if !dry_run {
        std::fs::create_dir_all(&version_dir).map_err(|err| CliError::create(&version_dir, err))?;
    }

    let (mut written, mut skipped) = (0, 0);

    for (file_name, expected_hash) in &files {
        let local_path = version_dir.join(file_name);

        if local_file_matches(&local_path, expected_hash, force, &version, &name)? {
            skipped += 1;
            continue;
        }

        if dry_run {
            written += 1;
            continue;
        }

        let remote_content = resolved_source.fetch_file(&version, file_name)?;
        let actual_hash = sha256_hex(&remote_content);

        if actual_hash != *expected_hash {
            return Err(CliError::message(format!(
                "hash mismatch for `{file_name}`: expected {expected_hash}, got {actual_hash}"
            )));
        }

        std::fs::write(&local_path, &remote_content)
            .map_err(|err| CliError::write(&local_path, err))?;
        written += 1;
    }

    let computed_hash = compute_component_hash(&files);

    if computed_hash != component_hash {
        return Err(CliError::message(format!(
            "component hash mismatch for `{name}@{version}`: expected {component_hash}, got {computed_hash}"
        )));
    }

    let root_manifest_path = component_dir.join("manifest.json");
    let root_manifest = Manifest {
        name: original_name.clone(),
        version: version.clone(),
        dependencies: dependencies.clone(),
    }
    .to_json();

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
            .map_err(|err| CliError::write(&root_manifest_path, err))?;
        std::fs::write(
            &version_manifest_path,
            version_manifest.to_json().into_bytes(),
        )
        .map_err(|err| CliError::write(&version_manifest_path, err))?;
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

    if let Some(parent_key) = parent_not_in_dependents(parent, &dependents) {
        dependents.push(parent_key);
    }

    let dep_keys = dep_resolutions
        .iter()
        .map(|d| LockFile::key(&d.name, &d.version))
        .collect::<Vec<_>>();

    let (lock_source, lock_revision) = lock_source_and_revision(&source, &resolved_source);
    lock.add_component(
        LockEntry {
            name: name.clone(),
            version: version.clone(),
            source: lock_source.clone(),
            revision: lock_revision,
            hash: component_hash,
            dependents,
        },
        &dep_keys,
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

pub(super) fn parent_not_in_dependents(
    parent: Option<&str>,
    dependents: &[String],
) -> Option<String> {
    let parent_key = parent?;
    let key = parent_key.to_string();

    if dependents.contains(&key) {
        None
    } else {
        Some(key)
    }
}
