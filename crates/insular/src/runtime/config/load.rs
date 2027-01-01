use super::error::invalid;
use super::parse::parse_with_root;
use super::*;

/// Load `insular.json` from `root`, applying defaults for missing keys.
pub fn load(root: &Path) -> Result<SiteConfig, ConfigError> {
    let path = root.join("insular.json");

    if !path.exists() {
        let mut config = SiteConfig::default();
        config.aliases = config
            .aliases
            .with_components_root(root.join("components"))
            .with_content_root(root.join("content"));
        return Ok(config);
    }

    let source = std::fs::read_to_string(&path).map_err(|err| ConfigError::Io(format!("{err}")))?;
    parse_with_root(&source, root)
}

pub(super) fn resolve_alias_path(
    root: Option<&Path>,
    key: &str,
    path: &Path,
) -> Result<PathBuf, ConfigError> {
    let Some(root) = root else {
        return Ok(path.to_path_buf());
    };

    if path.is_absolute() {
        return Err(invalid(
            "aliases",
            format!("alias `{key}` must be a relative path"),
        ));
    }

    let resolved = normalize_path(&root.join(path));

    if !resolved.starts_with(root) {
        return Err(invalid(
            "aliases",
            format!("alias `{key}` resolves outside the site root"),
        ));
    }

    Ok(resolved)
}

pub(super) fn resolve_theme_path(
    root: Option<&Path>,
    index: usize,
    path: &Path,
) -> Result<PathBuf, ConfigError> {
    let Some(root) = root else {
        return Ok(path.to_path_buf());
    };

    if path.is_absolute() {
        return Err(invalid(
            format!("theme[{index}]"),
            "must be a relative path",
        ));
    }

    if path.components().any(|c| c.as_os_str() == "..") {
        return Err(invalid(format!("theme[{index}]"), "must not contain `..`"));
    }

    let resolved = normalize_path(&root.join(path));

    if !resolved.starts_with(root) {
        return Err(invalid(
            format!("theme[{index}]"),
            format!("`{}` resolves outside the site root", path.display()),
        ));
    }

    Ok(resolved)
}

pub(super) fn resolve_design_path(
    root: Option<&Path>,
    path: &Path,
) -> Result<PathBuf, ConfigError> {
    let Some(root) = root else {
        return Ok(path.to_path_buf());
    };

    if path.is_absolute() {
        return Err(invalid("design.system", "must be a relative path"));
    }

    if path.components().any(|c| c.as_os_str() == "..") {
        return Err(invalid("design.system", "must not contain `..`"));
    }

    let resolved = normalize_path(&root.join(path));

    if !resolved.starts_with(root) {
        return Err(invalid(
            "design.system",
            format!("`{}` resolves outside the site root", path.display()),
        ));
    }

    Ok(resolved)
}

/// Normalize a path by resolving `.` and `..` segments without touching the
/// filesystem.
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
                stack.push(prefix.as_os_str().to_os_string());
            }
        }
    }

    if stack.is_empty() {
        PathBuf::from(".")
    } else {
        stack.iter().collect()
    }
}
