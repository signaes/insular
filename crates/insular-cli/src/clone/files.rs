//! Writing cloned component files to disk.

use std::path::Path;

use crate::error::CliError;

pub(super) fn write_if_present(
    source: &crate::add::ResolvedSource,
    target_dir: &Path,
    source_name: &str,
    output_name: &str,
) -> Result<(), CliError> {
    if let Some(bytes) = source.fetch_root_file(source_name)? {
        write_file(target_dir, output_name, &bytes)?;
    }
    Ok(())
}

pub(super) fn write_file(target_dir: &Path, file_name: &str, bytes: &[u8]) -> Result<(), CliError> {
    let path = target_dir.join(file_name);
    std::fs::write(&path, bytes).map_err(|err| CliError::write(&path, err))
}
