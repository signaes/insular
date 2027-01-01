use super::*;

mod error;
pub use self::error::PreviewError;

/// Discover preview prop variants for `html_path`.
///
/// `<stem>.preview.json` becomes the default variant; `<stem>.preview.<name>.json`
/// becomes a named variant. Variants and errors are sorted so the default
/// variant comes first. Every malformed preview file is reported; a non-object
/// root, invalid JSON, or an unreadable file is an error rather than empty props.
pub fn list_preview_variants(html_path: &Path) -> Result<Vec<Variant>, Vec<PreviewError>> {
    let Some(stem) = html_path.file_stem().and_then(|s| s.to_str()) else {
        return Ok(Vec::new());
    };
    let parent = html_path.parent().unwrap_or(Path::new(""));

    let prefix = format!("{stem}.preview.");
    let default_name = format!("{stem}.preview.json");

    let Ok(entries) = std::fs::read_dir(parent) else {
        return Ok(Vec::new());
    };

    let mut candidates: Vec<(Option<String>, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };

        let variant = if name == default_name {
            Some(None)
        } else {
            name.strip_prefix(&prefix)
                .and_then(|suffix| suffix.strip_suffix(".json"))
                .map(|variant_name| Some(variant_name.to_string()))
        };

        let Some(variant) = variant else { continue };
        candidates.push((variant, entry.path()));
    }

    candidates.sort_by(|a, b| a.0.cmp(&b.0));

    let mut variants = Vec::new();
    let mut errors = Vec::new();

    for (name, path) in candidates {
        match load_props(&path) {
            Ok(props) => variants.push(Variant { name, props }),
            Err(error) => errors.push(error),
        }
    }

    if errors.is_empty() {
        Ok(variants)
    } else {
        Err(errors)
    }
}

/// Load props from a preview JSON file, returning structured read/parse errors.
pub(super) fn load_props(path: &Path) -> Result<insular_core::Props, PreviewError> {
    let source = std::fs::read_to_string(path).map_err(|err| PreviewError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })?;
    let value = insular_core::json::decode(&source).map_err(|error| PreviewError::Json {
        path: path.to_path_buf(),
        error,
    })?;

    match value {
        insular_core::Value::Map(map) => Ok(map),
        _ => Err(PreviewError::NotAnObject {
            path: path.to_path_buf(),
        }),
    }
}
