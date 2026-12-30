use super::*;

pub(super) fn select_layout<'a>(
    sidecar_value: &'a crate::site::build::SidecarValue,
    config_layout: Option<&'a String>,
) -> Option<&'a String> {
    match sidecar_value.layout.as_ref() {
        Some(Some(name)) => Some(name),
        Some(None) => None,
        None => config_layout,
    }
}

pub(super) fn collect_missing_assets(
    asset_functions: &crate::site::assets::AssetFunctions,
    logical_path: &Path,
) -> Vec<Diagnostic> {
    asset_functions
        .take_missing()
        .into_iter()
        .map(|missing| {
            let message = if let Some(path) = missing.strip_prefix("json:") {
                format!("missing JSON data `{path}`")
            } else {
                format!("missing static asset `{missing}`")
            };
            Diagnostic::new(logical_path, 1, 1, message)
        })
        .collect()
}

pub(super) fn is_full_document(template: &Template) -> bool {
    for root in template.nodes(&BTreeMap::new(), &Slots::default()) {
        match root {
            mrk::Node::Raw(text) => {
                let lower = text.to_ascii_lowercase();

                if lower.starts_with("<!doctype") {
                    return true;
                }
            }
            mrk::Node::Element(el) if el.name == "html" => return true,
            _ => {}
        }
    }

    false
}
