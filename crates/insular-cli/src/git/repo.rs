//! Git executable wrappers: default branch, cloning, and command execution.

use std::path::Path;

use crate::error::CliError;

use super::run_git;
use super::types::GitRef;

/// Resolve the remote's default branch name.
pub(crate) fn resolve_default_branch(url: &str) -> Result<String, CliError> {
    let output = run_git(&["ls-remote", "--symref", url, "HEAD"], None)?;
    parse_default_branch(&output)
}

pub(super) fn parse_default_branch(output: &str) -> Result<String, CliError> {
    let first_line = output.lines().next().ok_or_else(|| {
        CliError::message("cannot resolve default branch: empty response from git")
    })?;

    let stripped = first_line
        .strip_prefix("ref: ")
        .ok_or_else(|| CliError::message(format!("unexpected symref output: `{first_line}`")))?;

    let branch = stripped
        .strip_suffix("\tHEAD")
        .ok_or_else(|| CliError::message(format!("unexpected symref output: `{first_line}`")))?;

    let branch = branch
        .strip_prefix("refs/heads/")
        .unwrap_or(branch)
        .to_string();

    Ok(branch)
}

/// Clone a git repository into `dest` and check out `ref_spec`.
///
/// Returns the resolved commit SHA of the checked-out tree.
pub(crate) fn clone_repo(url: &str, ref_spec: &GitRef, dest: &Path) -> Result<String, CliError> {
    match ref_spec {
        GitRef::Default => clone_shallow(url, None, dest),
        GitRef::Branch(name) | GitRef::Tag(name) => clone_shallow(url, Some(name), dest),
        GitRef::Rev(sha) => clone_full_and_checkout(url, sha, dest),
    }
}

fn clone_shallow(url: &str, branch: Option<&str>, dest: &Path) -> Result<String, CliError> {
    let mut args = vec!["clone", "--depth", "1"];

    if let Some(branch) = branch {
        args.push("--branch");
        args.push(branch);
    }
    args.push(url);
    let dest_str = dest.to_string_lossy();
    args.push(&dest_str);

    run_git(&args, None)?;
    read_head_sha(dest)
}

fn clone_full_and_checkout(url: &str, rev: &str, dest: &Path) -> Result<String, CliError> {
    run_git(&["clone", url, &dest.to_string_lossy()], None)?;

    run_git(&["checkout", rev], Some(dest))?;
    read_head_sha(dest)
}

fn read_head_sha(dest: &Path) -> Result<String, CliError> {
    let output = run_git(&["rev-parse", "HEAD"], Some(dest))?;
    Ok(output.trim().to_string())
}
