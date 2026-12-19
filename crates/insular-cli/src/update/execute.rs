//! Applying a planned component update or downgrade.

use std::path::Path;

use crate::add::{self, Context, Source};
use crate::error::CliError;
use crate::lock::{LockEntry, LockFile};
use crate::output::Output;

use super::Options;
use super::plan::{Kind, UpdateResult};
use super::verify::read_root_name;

pub(super) struct Operation<'a> {
    pub(super) name: &'a str,
    pub(super) component_dir: &'a Path,
    pub(super) old_entry: &'a LockEntry,
    pub(super) target_version: &'a str,
    pub(super) kind: Kind,
    pub(super) options: &'a Options,
}

pub(super) fn merge_dependents(new_entry: &mut crate::lock::LockEntry, dependents: &[String]) {
    for dep in dependents {
        if !new_entry.dependents.contains(dep) {
            new_entry.dependents.push(dep.clone());
        }
    }
}

pub(super) fn replace_dependent_key(
    lock: &mut LockFile,
    dep_key: &str,
    old_key: &str,
    new_key: &str,
) {
    let Some(deps) = lock.graph.get_mut(dep_key) else {
        return;
    };
    let Some(pos) = deps.iter().position(|d| d == old_key) else {
        return;
    };
    deps[pos] = new_key.to_string();
}

pub(super) fn execute_update(
    operation: &Operation,
    lock: &mut LockFile,
    components_dir: &Path,
    out: Output,
) -> Result<(), CliError> {
    let name = operation.name;
    let component_dir = operation.component_dir;
    let old_entry = operation.old_entry;
    let target_version = operation.target_version;
    let kind = operation.kind;
    let options = operation.options;

    let old_original_name = read_root_name(component_dir)?;
    let old_key = LockFile::key(&old_entry.name, &old_entry.version);

    let source = Source::parse(&old_entry.source)?;
    let source = match &options.git_ref {
        Some(ref_spec) => source.with_git_ref(ref_spec.clone()),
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
            options.force,
        )?
    } else {
        let target_source = format!("{}/v{target_version}", source.base());
        add::install(
            &target_source,
            as_name,
            None,
            lock,
            &mut ctx,
            false,
            options.force,
        )?
    };
    let new_key = LockFile::key(&resolution.name, &resolution.version);

    if resolution.version != target_version {
        return Err(CliError::message(format!(
            "update produced version `{}` but expected `{target_version}`",
            resolution.version
        )));
    }

    let new_original_name = read_root_name(component_dir)?;

    if old_original_name != new_original_name {
        return Err(CliError::message(format!(
            "component identity changed from `{old_original_name}` to `{new_original_name}`; aborting"
        )));
    }

    if let Some(new_entry) = lock.components.get_mut(&new_key) {
        merge_dependents(new_entry, &old_entry.dependents);
    }

    for dep_key in &old_entry.dependents {
        replace_dependent_key(lock, dep_key, &old_key, &new_key);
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
