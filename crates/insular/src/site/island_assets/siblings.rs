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
    let css = html_path.with_extension("css");
    let ts = html_path.with_extension("ts");
    let js = html_path.with_extension("js");

    let js_asset = if ts.is_file() {
        warn_if_js_exists(&ts, &js);
        Some(SiblingJs::TypeScript(ts))
    } else if js.is_file() {
        Some(SiblingJs::JavaScript(js))
    } else {
        None
    };

    (if css.is_file() { Some(css) } else { None }, js_asset)
}

fn warn_if_js_exists(ts: &Path, js: &Path) {
    if js.is_file() {
        eprintln!(
            "warning: both `{}` and `{}` exist; using TypeScript",
            ts.display(),
            js.display()
        );
    }
}
