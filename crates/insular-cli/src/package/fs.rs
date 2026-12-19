//! Filesystem and warning helpers for packaging.

use std::path::Path;

use crate::error::CliError;
use crate::output::Output;

pub(super) fn warn_ts_shadow(ts_source: &Path, js_source: &Path, out: Output) {
    if ts_shadows_js(js_source, out) {
        eprintln!(
            "warning: both `{}` and `{}` exist; using TypeScript",
            ts_source.display(),
            js_source.display()
        );
    }
}

fn ts_shadows_js(js_source: &Path, out: Output) -> bool {
    js_source.is_file() && matches!(out, Output::Text)
}

pub(super) fn write_if_not_dry_run(
    target: &Path,
    content: &[u8],
    dry_run: bool,
) -> Result<(), CliError> {
    if dry_run {
        return Ok(());
    }

    std::fs::write(target, content).map_err(|err| CliError::write(target, err))?;
    Ok(())
}
