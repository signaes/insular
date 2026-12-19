//! Output path validation and normalization.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::SiteError;

pub(super) fn insert_output_path(paths: &mut BTreeSet<PathBuf>, path: &Path) -> bool {
    let normalized = normalize_path(path);
    paths.insert(normalized)
}

pub(super) fn validate_out(root: &Path, out: &Path) -> Result<(), SiteError> {
    let absolute_root = normalize_path(
        &root
            .canonicalize()
            .map_err(|err| SiteError::Io(format!("cannot canonicalize root: {err}")))?,
    );

    let absolute_out = if out.is_absolute() {
        out.canonicalize().unwrap_or_else(|_| normalize_path(out))
    } else {
        normalize_path(&absolute_root.join(out))
    };

    if !absolute_out.starts_with(&absolute_root) {
        return Err(SiteError::Io(format!(
            "out `{}` resolves outside the site root",
            out.display()
        )));
    }

    if absolute_out == absolute_root {
        return Err(SiteError::Io(format!(
            "out `{}` resolves to the site root",
            out.display()
        )));
    }

    if absolute_out.join(".git").is_dir() {
        return Err(SiteError::Io(format!(
            "out `{}` contains a `.git` directory",
            out.display()
        )));
    }

    let home = std::env::var_os("HOME");

    if is_home_dir(&absolute_out, home.as_deref()) {
        return Err(SiteError::Io(
            "out resolves to the home directory".to_string(),
        ));
    }

    Ok(())
}

fn is_home_dir(path: &Path, home: Option<&std::ffi::OsStr>) -> bool {
    home.is_some_and(|home| path == Path::new(home))
}

pub(super) fn normalize_path(path: &Path) -> PathBuf {
    let mut stack: Vec<std::ffi::OsString> = Vec::new();

    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => stack.push(part.to_os_string()),
            std::path::Component::ParentDir => {
                if !stack.is_empty() {
                    stack.pop();
                }
            }
            std::path::Component::RootDir => {
                stack.clear();
                stack.push(std::ffi::OsString::from("/"));
            }
            #[cfg(not(windows))]
            std::path::Component::CurDir | std::path::Component::Prefix(_) => {}
            #[cfg(windows)]
            std::path::Component::CurDir => {}
            #[cfg(windows)]
            std::path::Component::Prefix(prefix) => {
                stack.clear();
                stack.push(prefix.as_os_str().to_os_string());
            }
        }
    }

    let mut result = PathBuf::new();

    for part in stack {
        result.push(part);
    }

    result
}

pub(crate) fn posix_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}
