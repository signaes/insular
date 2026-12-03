//! The `insular component update` and `insular component downgrade` commands.
//!
//! These commands mutate components installed via `insular component add`. They
//! refuse to act on cloned components, detect local modifications, verify
//! hashes, and update `insular.lock.json` while preserving dependents.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;

use crate::add::{self, Context, Source};
use crate::git::GitRef;
use crate::lock::{LockEntry, LockFile};
use crate::output::Output;

/// Kind of lifecycle mutation being performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Move to a newer or default version.
    Update,

    /// Move to an explicit older version.
    Downgrade,
}

impl Kind {
    fn verb(self) -> &'static str {
        match self {
            Self::Update => "update",
            Self::Downgrade => "downgrade",
        }
    }

    fn past(self) -> &'static str {
        match self {
            Self::Update => "Updated",
            Self::Downgrade => "Downgraded",
        }
    }
}

/// Structured output for a completed update or downgrade.
#[derive(Serialize)]
struct UpdateResult {
    ok: bool,
    name: String,
    from_version: String,
    to_version: String,
    source: String,
    removed: Vec<String>,
}

/// One row in the update/downgrade plan.
#[derive(Clone, Serialize)]
struct PlanEntry {
    name: String,
    current_version: String,
    target_version: String,
    source: String,
}

/// Structured output for a dry-run plan.
#[derive(Serialize)]
struct PlanResult {
    ok: bool,
    kind: String,
    changes: Vec<PlanEntry>,
}

/// Run `insular component update <path> [--version] ...` or `update --all ...`.
#[allow(clippy::too_many_arguments)]
pub fn run_update(
    path: Option<&str>,
    all: bool,
    components_dir: &Path,
    version: Option<&str>,
    git_ref: Option<GitRef>,
    force: bool,
    yes: bool,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if all {
        if path.is_some() {
            out.error("cannot pass a path with `--all`");
            return ExitCode::FAILURE;
        }
        return run_update_all(components_dir, version, git_ref, force, yes, dry_run, out);
    }

    let Some(path) = path else {
        out.error("missing component path; pass a path or use `--all`");
        return ExitCode::FAILURE;
    };

    match update_one(
        path,
        components_dir,
        version,
        git_ref,
        force,
        yes,
        dry_run,
        Kind::Update,
        out,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            out.error(&err);
            ExitCode::FAILURE
        }
    }
}

/// Run `insular component downgrade <path> --version ...`.
#[allow(clippy::too_many_arguments)]
pub fn run_downgrade(
    path: &str,
    components_dir: &Path,
    version: &str,
    git_ref: Option<GitRef>,
    force: bool,
    yes: bool,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    match update_one(
        path,
        components_dir,
        Some(version),
        git_ref,
        force,
        yes,
        dry_run,
        Kind::Downgrade,
        out,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            out.error(&err);
            ExitCode::FAILURE
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_one(
    path: &str,
    components_dir: &Path,
    target_version: Option<&str>,
    git_ref: Option<GitRef>,
    force: bool,
    yes: bool,
    dry_run: bool,
    kind: Kind,
    out: Output,
) -> Result<(), String> {
    let name = resolve_name(path, components_dir)?;
    let component_dir = components_dir.join(&name);
    let lock_path = LockFile::path_in(components_dir);
    let mut lock = LockFile::load(&lock_path)?;

    let current_version = read_root_version(&component_dir)?;
    let old_key = LockFile::key(&name, &current_version);
    let old_entry = lock
        .components
        .get(&old_key)
        .ok_or_else(|| {
            format!(
                "`{name}` is not tracked in `{}`; only components added with `insular component add` can be updated",
                lock_path.display()
            )
        })?
        .clone();

    verify_no_local_modifications(&component_dir, &current_version, &old_entry.hash, &name)?;

    let source = Source::parse(&old_entry.source)?;
    let source = match &git_ref {
        Some(ref_spec) => source.with_git_ref(ref_spec.clone()),
        None => source,
    };
    let resolved = source.resolve()?;
    let target_version = resolve_target_version(&resolved, target_version, &current_version, kind)?;

    if let Some(sha) = resolved.git_sha() {
        let ref_changed = git_ref.is_some();
        let sha_changed = old_entry
            .revision
            .as_ref()
            .map(|locked| locked != sha)
            .unwrap_or(true);

        if !ref_changed && !sha_changed && target_version == current_version {
            out.print(
                &format!("`{name}` is already up to date at `{current_version}`"),
                &UpdateResult {
                    ok: true,
                    name: name.clone(),
                    from_version: current_version.clone(),
                    to_version: current_version,
                    source: old_entry.source.clone(),
                    removed: Vec::new(),
                },
            );
            return Ok(());
        }
    } else if target_version == current_version {
        out.print(
            &format!("`{name}` is already at version `{current_version}`"),
            &UpdateResult {
                ok: true,
                name: name.clone(),
                from_version: current_version.clone(),
                to_version: current_version,
                source: old_entry.source.clone(),
                removed: Vec::new(),
            },
        );
        return Ok(());
    }

    let plan = PlanEntry {
        name: name.clone(),
        current_version: current_version.clone(),
        target_version: target_version.clone(),
        source: old_entry.source.clone(),
    };

    if dry_run {
        print_plan(&[plan], kind, out);
        return Ok(());
    }

    if !yes {
        if matches!(out, Output::Json) {
            return Err("JSON mode requires `--yes` or `--dry-run`".to_string());
        }
        confirm_plan(&[plan], kind)?;
    }

    execute_update(
        &name,
        &component_dir,
        &old_entry,
        &target_version,
        git_ref,
        force,
        &mut lock,
        components_dir,
        kind,
        out,
    )?;

    lock.save(&lock_path)?;
    Ok(())
}

fn run_update_all(
    components_dir: &Path,
    version: Option<&str>,
    git_ref: Option<GitRef>,
    force: bool,
    yes: bool,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    match update_all(components_dir, version, git_ref, force, yes, dry_run, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            out.error(&err);
            ExitCode::FAILURE
        }
    }
}

fn update_all(
    components_dir: &Path,
    version: Option<&str>,
    git_ref: Option<GitRef>,
    force: bool,
    yes: bool,
    dry_run: bool,
    out: Output,
) -> Result<(), String> {
    let lock_path = LockFile::path_in(components_dir);
    let lock = LockFile::load(&lock_path)?;

    let mut plans = Vec::new();
    for entry in lock.components.values() {
        let component_dir = components_dir.join(&entry.name);
        let current_version = match read_root_version(&component_dir) {
            Ok(v) => v,
            Err(_) => continue,
        };

        let source = Source::parse(&entry.source)?;
        let source = match &git_ref {
            Some(ref_spec) => source.with_git_ref(ref_spec.clone()),
            None => source,
        };
        let resolved = source.resolve()?;
        let target_version =
            resolve_target_version(&resolved, version, &current_version, Kind::Update)?;

        let git_changed = resolved
            .git_sha()
            .map(|sha| {
                let sha_changed = entry
                    .revision
                    .as_ref()
                    .map(|locked| locked != sha)
                    .unwrap_or(true);
                git_ref.is_some() || sha_changed
            })
            .unwrap_or(false);

        if target_version != current_version || git_changed {
            plans.push(PlanEntry {
                name: entry.name.clone(),
                current_version,
                target_version,
                source: entry.source.clone(),
            });
        }
    }

    if plans.is_empty() {
        out.print_text("All components are up to date.");
        return Ok(());
    }

    if dry_run {
        print_plan(&plans, Kind::Update, out);
        return Ok(());
    }

    if !yes {
        if matches!(out, Output::Json) {
            return Err("JSON mode requires `--yes` or `--dry-run`".to_string());
        }
        confirm_plan(&plans, Kind::Update)?;
    }

    let mut lock = LockFile::load(&lock_path)?;
    for plan in &plans {
        let old_key = LockFile::key(&plan.name, &plan.current_version);
        let Some(old_entry) = lock.components.get(&old_key).cloned() else {
            out.print_text(&format!(
                "`{}` was already updated as a dependency; skipping",
                plan.name
            ));
            continue;
        };

        let component_dir = components_dir.join(&plan.name);
        execute_update(
            &plan.name,
            &component_dir,
            &old_entry,
            &plan.target_version,
            git_ref.clone(),
            force,
            &mut lock,
            components_dir,
            Kind::Update,
            out,
        )?;
    }

    lock.save(&lock_path)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn execute_update(
    name: &str,
    component_dir: &Path,
    old_entry: &LockEntry,
    target_version: &str,
    git_ref: Option<GitRef>,
    force: bool,
    lock: &mut LockFile,
    components_dir: &Path,
    kind: Kind,
    out: Output,
) -> Result<(), String> {
    let old_original_name = read_root_name(component_dir)?;
    let old_key = LockFile::key(&old_entry.name, &old_entry.version);

    let source = Source::parse(&old_entry.source)?;
    let source = match git_ref {
        Some(ref_spec) => source.with_git_ref(ref_spec),
        None => source,
    };

    let as_name = if name == old_original_name {
        None
    } else {
        Some(name)
    };

    let mut ctx = Context::new(components_dir);
    let resolution = if matches!(source, Source::Git(_)) {
        add::install(
            &source.canonical(),
            as_name,
            None,
            lock,
            &mut ctx,
            false,
            force,
        )?
    } else {
        let target_source = format!("{}/v{target_version}", source.base());
        add::install(&target_source, as_name, None, lock, &mut ctx, false, force)?
    };
    let new_key = LockFile::key(&resolution.name, &resolution.version);

    if resolution.version != target_version {
        return Err(format!(
            "update produced version `{}` but expected `{target_version}`",
            resolution.version
        ));
    }

    let new_original_name = read_root_name(component_dir)?;
    if old_original_name != new_original_name {
        return Err(format!(
            "component identity changed from `{old_original_name}` to `{new_original_name}`; aborting"
        ));
    }

    if let Some(new_entry) = lock.components.get_mut(&new_key) {
        for dep in &old_entry.dependents {
            if !new_entry.dependents.contains(dep) {
                new_entry.dependents.push(dep.clone());
            }
        }
    }

    for dep_key in &old_entry.dependents {
        if let Some(deps) = lock.graph.get_mut(dep_key)
            && let Some(pos) = deps.iter().position(|d| d == &old_key)
        {
            deps[pos] = new_key.clone();
        }
    }

    lock.components.remove(&old_key);
    lock.graph.remove(&old_key);

    out.print(
        &format!(
            "{} `{}` from version `{}` to `{}`",
            kind.past(),
            name,
            old_entry.version,
            target_version
        ),
        &UpdateResult {
            ok: true,
            name: name.to_string(),
            from_version: old_entry.version.clone(),
            to_version: target_version.to_string(),
            source: old_entry.source.clone(),
            removed: vec![old_key],
        },
    );

    Ok(())
}

fn resolve_target_version(
    source: &add::ResolvedSource,
    requested: Option<&str>,
    current_version: &str,
    kind: Kind,
) -> Result<String, String> {
    let target = match requested {
        Some(v) => v.to_string(),
        None => {
            let root_source = source.root_manifest()?;
            let (_, default_version, _) = add::parse_manifest(&root_source)?;
            default_version
        }
    };

    if kind == Kind::Downgrade && !version_less(&target, current_version) {
        return Err(format!(
            "downgrade target `{target}` must be lower than current `{current_version}`"
        ));
    }

    Ok(target)
}

fn version_less(a: &str, b: &str) -> bool {
    let a_parts: Vec<u32> = a.split('.').filter_map(|s| s.parse().ok()).collect();
    let b_parts: Vec<u32> = b.split('.').filter_map(|s| s.parse().ok()).collect();

    for (a_part, b_part) in a_parts.iter().zip(b_parts.iter()) {
        if a_part != b_part {
            return a_part < b_part;
        }
    }

    a_parts.len() < b_parts.len()
}

fn resolve_name(path: &str, components_dir: &Path) -> Result<String, String> {
    let path = PathBuf::from(path);
    let resolved = if path.is_absolute() {
        path
    } else {
        components_dir.join(&path)
    };

    if !resolved.is_dir() {
        return Err(format!("component path `{}` not found", resolved.display()));
    }

    resolved
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("invalid component path `{}`", resolved.display()))
}

fn read_root_version(component_dir: &Path) -> Result<String, String> {
    let manifest_path = component_dir.join("manifest.json");
    let source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| format!("cannot read `{}`: {err}", manifest_path.display()))?;
    let (_, version, _) = add::parse_manifest(&source)?;
    Ok(version)
}

fn read_root_name(component_dir: &Path) -> Result<String, String> {
    let manifest_path = component_dir.join("manifest.json");
    let source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| format!("cannot read `{}`: {err}", manifest_path.display()))?;
    let (name, _, _) = add::parse_manifest(&source)?;
    Ok(name)
}

fn verify_no_local_modifications(
    component_dir: &Path,
    version: &str,
    expected_hash: &str,
    name: &str,
) -> Result<(), String> {
    let actual_hash = compute_installed_hash(component_dir, version).map_err(|err| {
        format!("component `{name}` has local modifications; revert them before updating ({err})")
    })?;
    if actual_hash != expected_hash {
        return Err(format!(
            "component `{name}` has local modifications; revert them before updating"
        ));
    }
    Ok(())
}

fn compute_installed_hash(component_dir: &Path, version: &str) -> Result<String, String> {
    let version_dir = component_dir.join("dist").join(format!("v{version}"));
    let manifest_path = version_dir.join("manifest.json");
    let source = std::fs::read_to_string(&manifest_path)
        .map_err(|err| format!("cannot read `{}`: {err}", manifest_path.display()))?;
    let manifest = add::parse_version_manifest(&source)?;

    for (file_name, expected_hash) in &manifest.files {
        let file_path = version_dir.join(file_name);
        let content = std::fs::read(&file_path)
            .map_err(|err| format!("cannot read `{}`: {err}", file_path.display()))?;
        let actual_hash = add::sha256_hex(&content);
        if actual_hash != *expected_hash {
            return Err(format!(
                "file `{file_name}` in `{name}@{version}` has been modified locally",
                name = manifest.name
            ));
        }
    }

    Ok(add::compute_component_hash(&manifest.files))
}

fn confirm_plan(plans: &[PlanEntry], kind: Kind) -> Result<(), String> {
    eprintln!("Will {}:", kind.verb());
    for plan in plans {
        eprintln!(
            "  {}  {} → {}  ({})",
            plan.name, plan.current_version, plan.target_version, plan.source
        );
    }
    eprint!("Proceed? [y/N] ");

    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .map_err(|err| format!("cannot read confirmation: {err}"))?;

    let trimmed = input.trim().to_lowercase();
    if trimmed != "y" && trimmed != "yes" {
        return Err("cancelled".to_string());
    }

    Ok(())
}

fn print_plan(plans: &[PlanEntry], kind: Kind, out: Output) {
    out.print(
        &format!("Would {} {} component(s)", kind.verb(), plans.len()),
        &PlanResult {
            ok: true,
            kind: kind.verb().to_string(),
            changes: plans.to_vec(),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_update_{n}"));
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
        add::sha256_hex(content.as_bytes())
    }

    fn component_hash(files: &[(String, String)]) -> String {
        let map: std::collections::BTreeMap<String, String> = files.iter().cloned().collect();
        add::compute_component_hash(&map)
    }

    fn package_component(dir: &Path, version: &str) {
        let files_hash = hash_of("<button></button>");
        let hash = component_hash(&[("button.html".to_string(), files_hash.clone())]);
        write_file(
            dir,
            &format!("dist/v{version}/manifest.json"),
            &format!(
                r#"{{"name":"button","version":"{version}","hash":"{hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        write_file(
            &dir.join(format!("dist/v{version}")),
            "button.html",
            "<button></button>",
        );
        write_file(
            dir,
            "manifest.json",
            &format!(r#"{{"name":"button","version":"{version}"}}"#),
        );
    }

    fn add_button(components_dir: &Path, registry: &Path, version: &str) {
        write_file(
            registry,
            "manifest.json",
            r#"{"name":"button","version":"1.0.0"}"#,
        );
        package_component(registry, version);

        add::run(
            &registry.to_string_lossy(),
            components_dir,
            None,
            false,
            Output::Text,
        );
    }

    #[test]
    fn updates_component_to_new_default_version() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        update_one(
            "button",
            &components_dir,
            None,
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        assert!(
            components_dir
                .join("button/dist/v2.0.0/button.html")
                .is_file()
        );
        assert!(
            components_dir
                .join("button/dist/v1.0.0/button.html")
                .is_file()
        );

        let manifest =
            std::fs::read_to_string(components_dir.join("button/manifest.json")).unwrap();
        assert!(manifest.contains(r#""version":"#));
        assert!(manifest.contains("2.0.0"));

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@2.0.0"));
        assert!(!lock.components.contains_key("button@1.0.0"));
    }

    #[test]
    fn updates_component_to_explicit_version() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        update_one(
            "button",
            &components_dir,
            Some("2.0.0"),
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@2.0.0"));
    }

    #[test]
    fn skips_when_already_up_to_date() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");

        update_one(
            "button",
            &components_dir,
            None,
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@1.0.0"));
        assert_eq!(lock.components.len(), 1);
    }

    #[test]
    fn detects_local_modifications() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        std::fs::write(
            components_dir.join("button/dist/v1.0.0/button.html"),
            "<button>modified</button>",
        )
        .unwrap();

        let err = update_one(
            "button",
            &components_dir,
            Some("2.0.0"),
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap_err();

        assert!(err.contains("local modifications"));
    }

    #[test]
    fn downgrade_to_older_version() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        update_one(
            "button",
            &components_dir,
            None,
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        update_one(
            "button",
            &components_dir,
            Some("1.0.0"),
            None,
            false,
            true,
            false,
            Kind::Downgrade,
            Output::Text,
        )
        .unwrap();

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@1.0.0"));
        assert!(!lock.components.contains_key("button@2.0.0"));
    }

    #[test]
    fn downgrade_rejects_same_version() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");

        let err = update_one(
            "button",
            &components_dir,
            Some("1.0.0"),
            None,
            false,
            true,
            false,
            Kind::Downgrade,
            Output::Text,
        )
        .unwrap_err();

        assert!(err.contains("must be lower"));
    }

    #[test]
    fn downgrade_rejects_newer_version() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        let err = update_one(
            "button",
            &components_dir,
            Some("2.0.0"),
            None,
            false,
            true,
            false,
            Kind::Downgrade,
            Output::Text,
        )
        .unwrap_err();

        assert!(err.contains("must be lower"));
    }

    #[test]
    fn update_all_plans_and_updates() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        update_all(
            &components_dir,
            None,
            None,
            false,
            true,
            false,
            Output::Text,
        )
        .unwrap();

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@2.0.0"));
    }

    #[test]
    fn update_preserves_as_name() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        let lock_path = LockFile::path_in(&components_dir);
        let mut lock = LockFile::load(&lock_path).unwrap();
        let entry = lock.components.get("button@1.0.0").unwrap().clone();
        lock.components.remove("button@1.0.0");
        lock.components.insert(
            "shadcn-button@1.0.0".to_string(),
            crate::lock::LockEntry {
                name: "shadcn-button".to_string(),
                version: "1.0.0".to_string(),
                source: entry.source,
                revision: entry.revision,
                hash: entry.hash,
                dependents: Vec::new(),
            },
        );
        lock.save(&lock_path).unwrap();

        std::fs::rename(
            components_dir.join("button"),
            components_dir.join("shadcn-button"),
        )
        .unwrap();

        update_one(
            "shadcn-button",
            &components_dir,
            Some("2.0.0"),
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        let lock = LockFile::load(&lock_path).unwrap();
        assert!(lock.components.contains_key("shadcn-button@2.0.0"));
        assert!(!lock.components.contains_key("shadcn-button@1.0.0"));

        let manifest =
            std::fs::read_to_string(components_dir.join("shadcn-button/manifest.json")).unwrap();
        assert!(manifest.contains("\"name\":\"button\""));
    }

    #[test]
    fn force_overwrites_mismatched_target_version() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        std::fs::create_dir_all(components_dir.join("button/dist/v2.0.0")).unwrap();
        std::fs::write(
            components_dir.join("button/dist/v2.0.0/button.html"),
            "<button>stale</button>",
        )
        .unwrap();
        let files_hash = hash_of("<button>stale</button>");
        let stale_hash = component_hash(&[("button.html".to_string(), files_hash.clone())]);
        std::fs::write(
            components_dir.join("button/dist/v2.0.0/manifest.json"),
            format!(
                r#"{{"name":"button","version":"2.0.0","hash":"{stale_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        )
        .unwrap();

        let err = update_one(
            "button",
            &components_dir,
            Some("2.0.0"),
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap_err();
        assert!(err.contains("different hash"));

        update_one(
            "button",
            &components_dir,
            Some("2.0.0"),
            None,
            true,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        let content =
            std::fs::read_to_string(components_dir.join("button/dist/v2.0.0/button.html")).unwrap();
        assert_eq!(content, "<button></button>");
    }

    #[test]
    fn dry_run_does_not_write_files() {
        let registry = temp_dir();
        let components_dir = temp_dir();

        add_button(&components_dir, &registry, "1.0.0");
        package_component(&registry, "2.0.0");

        update_one(
            "button",
            &components_dir,
            None,
            None,
            false,
            true,
            true,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        assert!(!components_dir.join("button/dist/v2.0.0").exists());

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@1.0.0"));
    }

    fn git_repo(name: &str) -> (PathBuf, String) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_git_test_update_{name}_{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        crate::git::run_git(&["init"], Some(&dir)).unwrap();
        crate::git::run_git(&["config", "user.email", "test@example.com"], Some(&dir)).unwrap();
        crate::git::run_git(&["config", "user.name", "Test"], Some(&dir)).unwrap();

        let url = format!("git+{}", dir.display());
        (dir, url)
    }

    fn commit_component(repo_dir: &Path, version: &str, html_content: &str, root_version: &str) {
        use crate::add::{compute_component_hash, sha256_hex};

        let files_hash = sha256_hex(html_content.as_bytes());
        let component_hash = compute_component_hash(&std::collections::BTreeMap::from([(
            "button.html".to_string(),
            files_hash.clone(),
        )]));

        crate::add::tests::write_file(
            repo_dir,
            "manifest.json",
            &format!(r#"{{"name":"button","version":"{root_version}"}}"#),
        );
        crate::add::tests::write_file(
            repo_dir,
            &format!("dist/v{version}/manifest.json"),
            &format!(
                r#"{{"name":"button","version":"{version}","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        );
        crate::add::tests::write_file(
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

    #[test]
    fn updates_git_component_when_commit_changes() {
        let (repo_dir, url) = git_repo("update_changes");
        let components_dir = temp_dir();

        commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
        crate::add::run(&url, &components_dir, None, false, Output::Text);

        commit_component(&repo_dir, "2.0.0", "<button>v2</button>", "2.0.0");

        update_one(
            "button",
            &components_dir,
            None,
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        let content =
            std::fs::read_to_string(components_dir.join("button/dist/v2.0.0/button.html")).unwrap();
        assert_eq!(content, "<button>v2</button>");

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert!(lock.components.contains_key("button@2.0.0"));
        assert!(!lock.components.contains_key("button@1.0.0"));
    }

    #[test]
    fn skips_git_update_when_sha_unchanged() {
        let (repo_dir, url) = git_repo("update_unchanged");
        let components_dir = temp_dir();

        commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
        crate::add::run(&url, &components_dir, None, false, Output::Text);

        update_one(
            "button",
            &components_dir,
            None,
            None,
            false,
            true,
            false,
            Kind::Update,
            Output::Text,
        )
        .unwrap();

        let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
        assert_eq!(lock.components.len(), 1);
        assert!(lock.components.contains_key("button@1.0.0"));
    }
}
