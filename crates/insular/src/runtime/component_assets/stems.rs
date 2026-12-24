use super::*;

/// Compute the URL-safe asset stem for a component relative to the components
/// root.
///
/// For `components/about/team.html` under the `components` root, this returns
/// `"about/team"`. The stem preserves the source directory structure so that
/// nested components with the same file name do not collide in output.
pub fn asset_stem(def: &ComponentDef, components_root: &Path) -> String {
    let normalized_def = normalize_component_path(&def.path);
    let normalized_root = normalize_component_path(components_root);
    let relative = crate::runtime::components::relative_path(&normalized_root, &normalized_def)
        .unwrap_or_default();
    relative
        .strip_suffix(".html")
        .map(|s| s.to_string())
        .unwrap_or(relative)
}

/// Normalize a path by resolving `.` and `..` segments without touching the
/// filesystem.
pub(super) fn normalize_component_path(path: &Path) -> PathBuf {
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

/// Determine which regular component asset stems need `<link>` / `<script>`
/// tags on a page.
///
/// Components that are also used as islands on the same page are excluded
/// because `island_assets` already links their siblings. The returned maps
/// are keyed by the asset stem and contain the corresponding component
/// definition.
pub fn regular_asset_stems(
    island_defs: &BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &BTreeMap<String, Rc<ComponentDef>>,
    components_root: &Path,
) -> (
    BTreeMap<String, Rc<ComponentDef>>,
    BTreeMap<String, Rc<ComponentDef>>,
) {
    let island_paths: BTreeSet<&Path> = island_defs.values().map(|d| d.path.as_path()).collect();

    let mut css = BTreeMap::new();
    let mut js = BTreeMap::new();

    for def in regular_defs.values() {
        if island_paths.contains(def.path.as_path()) {
            continue;
        }
        let stem = asset_stem(def, components_root);
        let (css_path, js_asset) = sibling_assets(def);

        if css_path.is_some() {
            css.insert(stem.clone(), def.clone());
        }

        if js_asset.is_some() {
            js.insert(stem, def.clone());
        }
    }

    (css, js)
}
