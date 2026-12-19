//! Gallery index helpers: component grouping and theme discovery.

use std::collections::BTreeMap;
use std::path::Path;

use insular::site::components::ComponentEntry;

/// Discover CSS theme files under `<root>/themes/`.
///
/// Returns a list of `(stem, root-relative path)` pairs sorted by path.
pub(crate) fn discover_themes(root: &Path) -> Vec<(String, String)> {
    let themes_dir = root.join("themes");

    if !themes_dir.is_dir() {
        return Vec::new();
    }

    let mut themes = Vec::new();
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(&themes_dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| is_theme_css(p))
        .collect();
    entries.sort();

    for path in entries {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let relative = insular::site::components::relative_path(root, &path).unwrap_or_default();
        themes.push((stem, relative));
    }

    themes
}

/// Group components by their directory path for the index page.
pub(crate) fn group_components(
    root: &Path,
    components: &[ComponentEntry],
) -> BTreeMap<String, Vec<ComponentEntry>> {
    let mut grouped: BTreeMap<String, Vec<ComponentEntry>> = BTreeMap::new();

    for component in components {
        let relative = insular::site::components::relative_path(root, &component.html_path)
            .unwrap_or_default();
        let group = insular::site::components::component_group(&relative);
        grouped.entry(group).or_default().push(component.clone());
    }
    grouped
}

fn is_theme_css(path: &Path) -> bool {
    path.is_file()
        && path.extension().and_then(|e| e.to_str()) == Some("css")
        && !path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.starts_with('.'))
}
