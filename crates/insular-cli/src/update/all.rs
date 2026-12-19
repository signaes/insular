//! `insular component update --all` planning and execution.

use std::path::Path;
use std::process::ExitCode;

use crate::add::Source;
use crate::error::CliError;
use crate::lock::{LockEntry, LockFile};
use crate::output::Output;

use super::execute::{Operation, execute_update};
use super::plan::{ConfirmFn, Kind, PlanEntry, confirm_plan, print_plan};
use super::target::resolve_target_version;
use super::verify::read_root_version;
use super::{Options, json_requires_yes};

pub(super) fn run_update_all(
    components_dir: &Path,
    version: Option<&str>,
    options: &Options,
    out: Output,
) -> ExitCode {
    match update_all(components_dir, version, options, out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            out.error(&err.to_string());
            ExitCode::FAILURE
        }
    }
}

pub(super) fn update_all(
    components_dir: &Path,
    version: Option<&str>,
    options: &Options,
    out: Output,
) -> Result<(), CliError> {
    update_all_with(components_dir, version, options, out, confirm_plan)
}

pub(super) fn update_all_with(
    components_dir: &Path,
    version: Option<&str>,
    options: &Options,
    out: Output,
    confirm: ConfirmFn,
) -> Result<(), CliError> {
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
        let source = match &options.git_ref {
            Some(ref_spec) => source.with_git_ref(ref_spec.clone()),
            None => source,
        };
        let resolved = source.resolve()?;
        let target_version =
            resolve_target_version(&resolved, version, &current_version, Kind::Update)?;

        let git_changed = resolved
            .git_sha()
            .map(|sha| git_ref_or_sha_changed(options, entry, sha))
            .unwrap_or(false);

        if needs_update(&current_version, &target_version, git_changed) {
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

    if options.dry_run {
        print_plan(&plans, Kind::Update, out);
        return Ok(());
    }

    if json_requires_yes(options, out) {
        return Err(CliError::message(
            "JSON mode requires `--yes` or `--dry-run`",
        ));
    }

    if !options.yes {
        confirm(&plans, Kind::Update)?;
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
            &Operation {
                name: &plan.name,
                component_dir: &component_dir,
                old_entry: &old_entry,
                target_version: &plan.target_version,
                kind: Kind::Update,
                options,
            },
            &mut lock,
            components_dir,
            out,
        )?;
    }

    lock.save(&lock_path)?;
    Ok(())
}

pub(super) fn git_ref_or_sha_changed(options: &Options, entry: &LockEntry, sha: &str) -> bool {
    let sha_changed = entry
        .revision
        .as_ref()
        .map(|locked| locked != sha)
        .unwrap_or(true);
    options.git_ref.is_some() || sha_changed
}

pub(super) fn needs_update(current_version: &str, target_version: &str, git_changed: bool) -> bool {
    target_version != current_version || git_changed
}
