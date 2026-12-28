use super::*;

/// Determine the URL-safe island name for a component file.
///
/// The name is the file stem of the component template. This matches the
/// default `:island="name"` value the gallery uses when a directory component
/// has a sibling `.js` island module.
pub fn island_name_for(html_path: &Path) -> Option<String> {
    html_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

/// Resolve the sibling `.css` and `.js`/`.ts` files for an island component.
///
/// If both `.ts` and `.js` siblings exist, `.ts` is preferred and a warning is
/// printed to stderr. The emitted artifact is always a `.js` file.
pub fn island_sibling_assets(html_path: &Path) -> (Option<PathBuf>, Option<SiblingJs>) {
    crate::runtime::component_assets::resolve_sibling_assets(html_path)
}
