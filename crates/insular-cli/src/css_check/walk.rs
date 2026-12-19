//! Filesystem walking and path helpers for the CSS static checks.

use std::path::{Component, Path, PathBuf};

use crate::error::CliError;

/// Read a file with a typed, path-named I/O error.
pub(super) fn read_text(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|err| CliError::read(path, err))
}

/// Collect every `.css` file under `root`, skipping build/vendor directories.
pub(super) fn collect_css_files(root: &Path) -> Result<Vec<PathBuf>, CliError> {
    let mut files = Vec::new();
    walk_css(root, &mut files)?;
    Ok(files)
}

fn walk_css(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CliError> {
    let mut entries = Vec::new();

    for entry in std::fs::read_dir(dir)
        .map_err(|err| CliError::io(format!("cannot read directory `{}`", dir.display()), err))?
    {
        entries.push(entry?);
    }

    entries.sort_by_key(|entry| entry.file_name());

    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();

        if is_skipped_dir(&name) {
            continue;
        }

        let path = entry.path();
        let metadata = std::fs::metadata(&path)
            .map_err(|err| CliError::io(format!("cannot read `{}`", path.display()), err))?;

        if metadata.is_dir() {
            walk_css(&path, out)?;
            continue;
        }

        if name.ends_with(".css") {
            out.push(path);
        }
    }

    Ok(())
}

fn is_skipped_dir(name: &str) -> bool {
    matches!(name, "dist" | "node_modules" | "out") || name.ends_with("-out")
}

/// Path relative to `root`, using forward slashes.
pub(super) fn relative_display(root: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(root).unwrap_or(file);
    relative.to_string_lossy().replace('\\', "/")
}

/// Lexically normalize `.` and `..` components without touching the filesystem.
pub(super) fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();

    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }

    out
}
