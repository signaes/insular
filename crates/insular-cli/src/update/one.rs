//! Single-component update/downgrade flow.

use std::path::Path;

use crate::add::{ResolvedSource, Source};
use crate::error::CliError;
use crate::lock::{LockEntry, LockFile};
use crate::output::Output;

use super::execute::{Operation, execute_update};
use super::plan::{ConfirmFn, Kind, PlanEntry, UpdateResult, confirm_plan, print_plan};
use super::target::{resolve_name, resolve_target_version};
use super::verify::{read_root_version, verify_no_local_modifications};
use super::{Options, json_requires_yes};

pub(super) fn update_one(
    path: &str,
    components_dir: &Path,
    target_version: Option<&str>,
    options: &Options,
    kind: Kind,
    out: Output,
) -> Result<(), CliError> {
    update_one_with(
        path,
        components_dir,
        target_version,
        options,
        kind,
        out,
        confirm_plan,
    )
}

pub(super) fn update_one_with(
    path: &str,
    components_dir: &Path,
    target_version: Option<&str>,
    options: &Options,
    kind: Kind,
    out: Output,
    confirm: ConfirmFn,
) -> Result<(), CliError> {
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
            CliError::message(format!(
                "`{name}` is not tracked in `{}`; only components added with `insular component add` can be updated",
                lock_path.display()
            ))
        })?
        .clone();

    verify_no_local_modifications(&component_dir, &current_version, &old_entry.hash, &name)?;

    let source = Source::parse(&old_entry.source)?;
    let source = match &options.git_ref {
        Some(ref_spec) => source.with_git_ref(ref_spec.clone()),
        None => source,
    };
    let resolved = source.resolve()?;
    let target_version = resolve_target_version(&resolved, target_version, &current_version, kind)?;

    let git_up_to_date = git_is_up_to_date(
        &resolved,
        options,
        &old_entry,
        &target_version,
        &current_version,
    );

    if git_up_to_date {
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

    let version_up_to_date = version_is_up_to_date(&resolved, &target_version, &current_version);

    if version_up_to_date {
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

    if options.dry_run {
        print_plan(&[plan], kind, out);
        return Ok(());
    }

    if json_requires_yes(options, out) {
        return Err(CliError::message(
            "JSON mode requires `--yes` or `--dry-run`",
        ));
    }

    if !options.yes {
        confirm(&[plan], kind)?;
    }

    execute_update(
        &Operation {
            name: &name,
            component_dir: &component_dir,
            old_entry: &old_entry,
            target_version: &target_version,
            kind,
            options,
        },
        &mut lock,
        components_dir,
        out,
    )?;

    lock.save(&lock_path)?;
    Ok(())
}

fn git_is_up_to_date(
    resolved: &ResolvedSource,
    options: &Options,
    old_entry: &LockEntry,
    target_version: &str,
    current_version: &str,
) -> bool {
    let Some(sha) = resolved.git_sha() else {
        return false;
    };
    let ref_changed = options.git_ref.is_some();
    let sha_changed = old_entry
        .revision
        .as_ref()
        .map(|locked| locked != sha)
        .unwrap_or(true);
    !ref_changed && !sha_changed && target_version == current_version
}

fn version_is_up_to_date(
    resolved: &ResolvedSource,
    target_version: &str,
    current_version: &str,
) -> bool {
    resolved.git_sha().is_none() && target_version == current_version
}
