use super::parse::parse;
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
    let mut config = parse(&source)?;
    config.aliases = resolve_aliases(root, &config.aliases)?;
    config.theme = resolve_theme_paths(root, &config.theme)?;
    config.design.system = config
        .design
        .system
        .as_ref()
        .map(|path| resolve_design_path(root, path))
        .transpose()?;
    Ok(config)
}

fn resolve_aliases(root: &Path, aliases: &Aliases) -> Result<Aliases, ConfigError> {
    let mut out = Aliases::new();

    for (key, path) in aliases.iter() {
        if path.is_absolute() {
            return Err(ConfigError::InvalidValue {
                field: "aliases".to_string(),
                message: format!("alias `{key}` must be a relative path"),
            });
        }
        let resolved = normalize_path(&root.join(path));

        if !resolved.starts_with(root) {
            return Err(ConfigError::InvalidValue {
                field: "aliases".to_string(),
                message: format!("alias `{key}` resolves outside the site root"),
            });
        }
        out.insert(key.clone(), resolved);
    }
    Ok(out
        .with_components_root(root.join("components"))
        .with_content_root(root.join("content")))
}

/// Normalize a path by resolving `.` and `..` segments without touching the
/// filesystem.
fn resolve_theme_paths(root: &Path, theme: &[PathBuf]) -> Result<Vec<PathBuf>, ConfigError> {
    let mut out = Vec::with_capacity(theme.len());

    for (index, path) in theme.iter().enumerate() {
        if path.is_absolute() {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: "must be a relative path".to_string(),
            });
        }

        if path.components().any(|c| c.as_os_str() == "..") {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: "must not contain `..`".to_string(),
            });
        }
        let resolved = normalize_path(&root.join(path));

        if !resolved.starts_with(root) {
            return Err(ConfigError::InvalidValue {
                field: format!("theme[{index}]"),
                message: format!("`{}` resolves outside the site root", path.display()),
            });
        }
        out.push(resolved);
    }
    Ok(out)
}

fn resolve_design_path(root: &Path, path: &Path) -> Result<PathBuf, ConfigError> {
    if path.is_absolute() {
        return Err(ConfigError::InvalidValue {
            field: "design.system".to_string(),
            message: "must be a relative path".to_string(),
        });
    }

    if path.components().any(|c| c.as_os_str() == "..") {
        return Err(ConfigError::InvalidValue {
            field: "design.system".to_string(),
            message: "must not contain `..`".to_string(),
        });
    }
    let resolved = normalize_path(&root.join(path));

    if !resolved.starts_with(root) {
        return Err(ConfigError::InvalidValue {
            field: "design.system".to_string(),
            message: format!("`{}` resolves outside the site root", path.display()),
        });
    }
    Ok(resolved)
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
