//! Git support for `insular component add`/`clone`/`update`/`downgrade`.
//!
//! All git operations are delegated to the `git` executable on the user's
//! `PATH`. Authentication is handled by the user's existing git / SSH setup;
//! `insular` does not manage credentials or tokens.

mod parse;
mod repo;
mod types;
mod url;

#[cfg(test)]
mod tests;

pub(crate) use parse::{is_git_url, is_http_url, parse_git_url};
pub(crate) use repo::{clone_repo, resolve_default_branch};
pub(crate) use types::{GitRef, GitSource};
pub(crate) use url::url_encode;

use std::path::Path;
use std::process::Command;

use crate::error::CliError;

pub(crate) fn run_git(args: &[&str], cwd: Option<&Path>) -> Result<String, CliError> {
    let mut cmd = Command::new("git");

    if let Some(cwd) = cwd {
        cmd.current_dir(cwd);
    }

    run_command(&mut cmd, args)
}

pub(super) fn run_command(cmd: &mut Command, args: &[&str]) -> Result<String, CliError> {
    cmd.args(args);

    let output = cmd
        .output()
        .map_err(|err| CliError::io(format!("failed to run `git {}`", args.join(" ")), err))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CliError::message(format!(
            "git {} failed: {stderr}",
            args.join(" ")
        )));
    }

    String::from_utf8(output.stdout).map_err(|err| {
        CliError::with_source(
            format!("git {} produced invalid UTF-8", args.join(" ")),
            err,
        )
    })
}
