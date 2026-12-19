//! Directory resolution helpers for the `insular` CLI.
//!
//! These helpers make defaults explicit and reproducible. Every command that
//! accepts a directory uses one of the functions below so the resolved path is
//! always predictable and can be reported back to the caller.

use std::path::{Path, PathBuf};

use crate::error::CliError;

const COMPONENTS_DIR: &str = "components";

/// Resolve a site directory argument relative to `base`.
///
/// Site commands (`check`, `build`, `dev`) default to the current directory.
pub fn resolve_site_dir(given: Option<&Path>, base: &Path) -> PathBuf {
    normalize_dir(given, base, Path::new("."))
}

/// Resolve a components directory argument relative to `base`.
///
/// Component commands default to `./components`. If `create` is `true` and the
/// directory does not exist, it is created. If `create` is `false` and the
/// directory does not exist, an error is returned.
pub fn resolve_components_dir(
    given: Option<&Path>,
    create: bool,
    base: &Path,
) -> Result<PathBuf, CliError> {
    let dir = normalize_dir(given, base, Path::new(COMPONENTS_DIR));

    if dir.is_dir() {
        return Ok(dir);
    }

    if create {
        std::fs::create_dir_all(&dir).map_err(|err| CliError::create(&dir, err))?;
        return Ok(dir);
    }

    Err(CliError::message(format!(
        "no components directory found at `{}`; pass a directory or create it",
        dir.display()
    )))
}

fn normalize_dir(given: Option<&Path>, base: &Path, default: &Path) -> PathBuf {
    let dir = given.unwrap_or(default);

    if dir.is_absolute() {
        dir.to_path_buf()
    } else {
        base.join(dir)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-dir-{n}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn resolve_site_dir_defaults_to_base() {
        let base = temp_dir();
        assert_eq!(resolve_site_dir(None, &base), base);
    }

    #[test]
    fn resolve_site_dir_uses_given_path() {
        let base = temp_dir();
        assert_eq!(
            resolve_site_dir(Some(Path::new("my-site")), &base),
            base.join("my-site")
        );
    }

    #[test]
    fn resolve_components_dir_defaults_to_components() {
        let base = temp_dir();
        fs::create_dir(base.join("components")).unwrap();

        let resolved = resolve_components_dir(None, false, &base).unwrap();
        assert_eq!(resolved, base.join("components"));
    }

    #[test]
    fn resolve_components_dir_errors_when_missing_and_not_create() {
        let base = temp_dir();

        let err = resolve_components_dir(None, false, &base).unwrap_err();
        assert!(err.to_string().contains("no components directory found"));
    }

    #[test]
    fn resolve_components_dir_creates_when_asked() {
        let base = temp_dir();

        let resolved = resolve_components_dir(None, true, &base).unwrap();
        assert_eq!(resolved, base.join("components"));
        assert!(base.join("components").is_dir());
    }

    #[test]
    fn resolve_components_dir_uses_given_path() {
        let base = temp_dir();
        fs::create_dir(base.join("ui")).unwrap();

        let resolved = resolve_components_dir(Some(Path::new("ui")), false, &base).unwrap();
        assert_eq!(resolved, base.join("ui"));
    }

    #[test]
    fn resolve_components_dir_handles_absolute_path_and_create_error() {
        let base = temp_dir();
        let absolute = temp_dir();
        let resolved = resolve_components_dir(Some(&absolute), false, &base).unwrap();
        assert_eq!(resolved, absolute);

        fs::write(base.join("blocker"), "x").unwrap();
        let err = resolve_components_dir(Some(Path::new("blocker/ui")), true, &base).unwrap_err();
        assert!(err.to_string().contains("cannot create"));
    }
}
