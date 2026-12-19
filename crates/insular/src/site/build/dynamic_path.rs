//! Dynamic route path substitution.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

pub(super) fn expected_dynamic_params(path: &Path) -> Vec<String> {
    let mut params = Vec::new();
    let total = path.components().count();

    for (i, component) in path.components().enumerate() {
        let name = component.as_os_str().to_string_lossy();
        let is_last = i == total - 1;
        let candidate: std::borrow::Cow<'_, str> = if is_last {
            Path::new(&*name)
                .file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or(name.clone())
        } else {
            name.clone()
        };

        if let Some(inner) = candidate
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
        {
            params.push(inner.to_string());
        }
    }
    params
}

pub(super) fn substitute_dynamic_path(
    template_path: &Path,
    params: &BTreeMap<String, String>,
) -> Result<PathBuf, Diagnostic> {
    let mut result = PathBuf::new();
    let total = template_path.components().count();

    for (i, component) in template_path.components().enumerate() {
        let is_last = i == total - 1;
        substitute_component(template_path, component, is_last, params, &mut result)?;
    }

    Ok(result)
}

fn substitute_component(
    template_path: &Path,
    component: std::path::Component<'_>,
    is_last: bool,
    params: &BTreeMap<String, String>,
    result: &mut PathBuf,
) -> Result<(), Diagnostic> {
    let name = component.as_os_str().to_string_lossy();

    if is_last {
        let stem = Path::new(&*name).file_stem().map(|s| s.to_string_lossy());
        let ext = Path::new(&*name).extension().map(|s| s.to_string_lossy());
        let Some(inner) = stem
            .as_deref()
            .and_then(|s| s.strip_prefix('[').and_then(|s| s.strip_suffix(']')))
        else {
            result.push(component.as_os_str());
            return Ok(());
        };

        let value = params.get(inner).ok_or_else(|| {
            Diagnostic::new(
                template_path,
                1,
                1,
                format!("missing dynamic route param `{inner}`"),
            )
        })?;
        validate_dynamic_param_value(template_path, inner, value)?;
        let new_name = match ext {
            Some(ext) => format!("{value}.{ext}"),
            None => value.clone(),
        };
        result.push(new_name);
        return Ok(());
    }

    if let Some(inner) = name.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let value = params.get(inner).ok_or_else(|| {
            Diagnostic::new(
                template_path,
                1,
                1,
                format!("missing dynamic route param `{inner}`"),
            )
        })?;
        validate_dynamic_param_value(template_path, inner, value)?;
        result.push(value);
        return Ok(());
    }

    result.push(component.as_os_str());
    Ok(())
}

pub(super) fn validate_dynamic_param_value(
    page_path: &Path,
    name: &str,
    value: &str,
) -> Result<(), Diagnostic> {
    if contains_path_separator_or_parent(value) {
        return Err(Diagnostic::new(
            page_path,
            1,
            1,
            format!("dynamic route param `{name}` value `{value}` contains `/` or `..`"),
        ));
    }

    if !value.chars().all(is_url_safe_dynamic_char) {
        return Err(Diagnostic::new(
            page_path,
            1,
            1,
            format!("dynamic route param `{name}` value `{value}` is not URL-safe"),
        ));
    }
    Ok(())
}

fn contains_path_separator_or_parent(value: &str) -> bool {
    value.contains('/') || value.contains('\\') || value == ".."
}

fn is_url_safe_dynamic_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~')
}
