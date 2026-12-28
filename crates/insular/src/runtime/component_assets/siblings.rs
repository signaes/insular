use super::*;

/// Resolve the sibling `.css` and `.js`/`.ts` files for a component template.
///
/// If both `.ts` and `.js` siblings exist, `.ts` is preferred and a warning is
/// printed to stderr. The returned script path is the source file; the build
/// compiles `.ts` to `.js` before emitting it.
pub(crate) fn resolve_sibling_assets(html_path: &Path) -> (Option<PathBuf>, Option<SiblingJs>) {
    let css = html_path.with_extension("css");
    let ts = html_path.with_extension("ts");
    let js = html_path.with_extension("js");

    let script = if ts.is_file() {
        warn_if_js_exists(&ts, &js);
        Some(SiblingJs::TypeScript(ts))
    } else if js.is_file() {
        Some(SiblingJs::JavaScript(js))
    } else {
        None
    };

    (css.is_file().then_some(css), script)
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
