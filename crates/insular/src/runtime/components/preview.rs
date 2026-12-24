use super::*;

/// Discover preview prop variants for `html_path`.
///
/// `<stem>.preview.json` becomes the default variant; `<stem>.preview.<name>.json`
/// becomes a named variant. Variants are sorted so the default variant is first.
pub fn list_preview_variants(html_path: &Path) -> Vec<Variant> {
    let Some(stem) = html_path.file_stem().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let parent = html_path.parent().unwrap_or(Path::new(""));

    let prefix = format!("{stem}.preview.");
    let default_name = format!("{stem}.preview.json");

    let mut variants = Vec::new();
    let Ok(entries) = std::fs::read_dir(parent) else {
        return variants;
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };

        if !name.ends_with(".json") {
            continue;
        }

        if name == default_name {
            let props = load_props(&entry.path());
            variants.push(Variant { name: None, props });
        } else if let Some(suffix) = name.strip_prefix(&prefix) {
            let variant_name = suffix.strip_suffix(".json").unwrap_or(suffix);
            let props = load_props(&entry.path());
            variants.push(Variant {
                name: Some(variant_name.to_string()),
                props,
            });
        }
    }

    variants.sort_by(|a, b| match (&a.name, &b.name) {
        (None, _) => std::cmp::Ordering::Less,
        (_, None) => std::cmp::Ordering::Greater,
        (Some(a), Some(b)) => a.cmp(b),
    });
    variants
}

/// Load props from a preview JSON file, returning empty props on any error.
fn load_props(path: &Path) -> insular_core::Props {
    match std::fs::read_to_string(path) {
        Ok(source) => match insular_core::json::decode(&source) {
            Ok(insular_core::Value::Map(map)) => map,
            _ => std::collections::BTreeMap::new(),
        },
        Err(_) => std::collections::BTreeMap::new(),
    }
}
