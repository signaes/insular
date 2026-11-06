//! Regular component asset helpers.
//!
//! This module collects non-island component definitions used on a page and
//! injects `<link>` / `<script>` tags for their sibling `.css` and `.js` files.
//! A sibling `.ts` file is preferred over `.js` and is transpiled to JavaScript
//! at build time. Assets are deduplicated by component tag, so multiple
//! instances of the same component on a page produce a single tag.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::{ComponentCall, ComponentDef, Node, Template};

/// Resolved JavaScript sibling for a component.
///
/// Components may have either a `.js` or a `.ts` sibling. TypeScript siblings
/// are transpiled to JavaScript before being emitted to the output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SiblingJs {
    /// A plain JavaScript file, copied verbatim.
    JavaScript(PathBuf),

    /// A TypeScript file, transpiled to JavaScript during the build.
    TypeScript(PathBuf),
}

impl SiblingJs {
    /// Path to the source file on disk.
    pub fn path(&self) -> &Path {
        match self {
            SiblingJs::JavaScript(path) | SiblingJs::TypeScript(path) => path,
        }
    }

    /// Whether the source is TypeScript and needs transpilation.
    pub fn is_typescript(&self) -> bool {
        matches!(self, SiblingJs::TypeScript(_))
    }
}

/// Collect component definitions used on a template, separated by usage kind.
///
/// The first returned map contains island usages keyed by the `:island` name.
/// The second map contains regular (non-island) usages keyed by component tag.
/// Both maps are populated recursively through nested component templates.
pub fn collect_component_defs(
    template: &Template,
) -> (
    BTreeMap<String, Rc<ComponentDef>>,
    BTreeMap<String, Rc<ComponentDef>>,
) {
    let mut island_defs = BTreeMap::new();
    let mut regular_defs = BTreeMap::new();
    let mut visited = BTreeSet::new();
    collect_from_template(template, &mut island_defs, &mut regular_defs, &mut visited);
    (island_defs, regular_defs)
}

fn collect_from_template(
    template: &Template,
    island_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    visited: &mut BTreeSet<PathBuf>,
) {
    for root in &template.roots {
        collect_from_node(root, island_defs, regular_defs, visited);
    }
}

fn collect_from_node(
    node: &Node,
    island_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &mut BTreeMap<String, Rc<ComponentDef>>,
    visited: &mut BTreeSet<PathBuf>,
) {
    match node {
        Node::Element(el) => {
            for child in &el.children {
                collect_from_node(child, island_defs, regular_defs, visited);
            }
        }
        Node::Component(ComponentCall {
            def,
            island,
            default_slot,
            named_slots,
            ..
        }) => {
            if let Some(name) = island {
                island_defs.insert(name.clone(), def.clone());
            } else {
                regular_defs.insert(def.tag.clone(), def.clone());
            }

            if visited.insert(def.path.clone()) {
                collect_from_template(&def.template, island_defs, regular_defs, visited);
            }

            for child in default_slot {
                collect_from_node(child, island_defs, regular_defs, visited);
            }
            for children in named_slots.values() {
                for child in children {
                    collect_from_node(child, island_defs, regular_defs, visited);
                }
            }
        }
        _ => {}
    }
}

/// Resolve the sibling `.css` and `.js`/`.ts` files for a component definition.
///
/// If both `.ts` and `.js` siblings exist, `.ts` is preferred and a warning is
/// printed to stderr. The emitted artifact is always a `.js` file.
pub fn sibling_assets(def: &ComponentDef) -> (Option<PathBuf>, Option<SiblingJs>) {
    let css = def.path.with_extension("css");
    let ts = def.path.with_extension("ts");
    let js = def.path.with_extension("js");

    let js_asset = if ts.is_file() {
        if js.is_file() {
            eprintln!(
                "warning: both `{}` and `{}` exist; using TypeScript",
                ts.display(),
                js.display()
            );
        }
        Some(SiblingJs::TypeScript(ts))
    } else if js.is_file() {
        Some(SiblingJs::JavaScript(js))
    } else {
        None
    };

    (if css.is_file() { Some(css) } else { None }, js_asset)
}

/// Compute the URL-safe asset stem for a component relative to the components
/// root.
///
/// For `components/about/team.html` under the `components` root, this returns
/// `"about/team"`. The stem preserves the source directory structure so that
/// nested components with the same file name do not collide in output.
pub fn asset_stem(def: &ComponentDef, components_root: &Path) -> String {
    let normalized_def = normalize_component_path(&def.path);
    let normalized_root = normalize_component_path(components_root);
    let relative = crate::site::components::relative_path(&normalized_root, &normalized_def)
        .unwrap_or_else(|| {
            normalized_def
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| def.tag.clone())
        });
    relative
        .strip_suffix(".html")
        .map(|s| s.to_string())
        .unwrap_or(relative)
}

/// Normalize a path by resolving `.` and `..` segments without touching the
/// filesystem.
fn normalize_component_path(path: &Path) -> PathBuf {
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
            std::path::Component::CurDir => {}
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

/// Inject regular component `<link>` and `<script>` tags into a rendered page.
///
/// `css_stems` and `js_stems` are asset stems such as `button` or
/// `about/team`. `base_path` is the URL prefix for component assets (e.g.
/// `/components/`). It must end with a slash.
pub fn inject_component_assets(
    html: &str,
    css_stems: &BTreeSet<String>,
    js_stems: &BTreeSet<String>,
    base_path: &str,
) -> String {
    let mut css_links = String::new();
    for stem in css_stems {
        css_links.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{base_path}{stem}.css\">\n"
        ));
    }

    let mut js_scripts = String::new();
    for stem in js_stems {
        js_scripts.push_str(&format!("<script src=\"{base_path}{stem}.js\"></script>\n"));
    }

    let mut result = html.to_string();

    let head_lower = result.to_ascii_lowercase();
    if let Some(pos) = head_lower.find("</head>") {
        result.insert_str(pos, &css_links);
    } else {
        result.insert_str(0, &css_links);
    }

    let body_lower = result.to_ascii_lowercase();
    if let Some(pos) = body_lower.find("</body>") {
        result.insert_str(pos, &js_scripts);
    } else {
        result.push_str(&js_scripts);
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn def_with_path(path: &str) -> ComponentDef {
        ComponentDef {
            path: PathBuf::from(path),
            tag: Path::new(path)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            template: Template {
                origin: PathBuf::from(path),
                roots: Vec::new(),
                imports: BTreeMap::new(),
                props: Vec::new(),
            },
            versioned: false,
            root: PathBuf::from("."),
            default_version: None,
        }
    }

    #[test]
    fn asset_stem_preserves_nested_directory_structure() {
        let root = Path::new("components");
        assert_eq!(
            asset_stem(&def_with_path("components/button.html"), root),
            "button"
        );
        assert_eq!(
            asset_stem(&def_with_path("components/about/team.html"), root),
            "about/team"
        );
        assert_eq!(
            asset_stem(&def_with_path("components/card/card.html"), root),
            "card/card"
        );
    }

    #[test]
    fn regular_asset_stems_excludes_island_defs() {
        let button = Rc::new(def_with_path("components/button.html"));
        let mut island_defs = BTreeMap::new();
        island_defs.insert("btn".to_string(), button.clone());

        let mut regular_defs = BTreeMap::new();
        regular_defs.insert("button".to_string(), button);

        let (css, js) = regular_asset_stems(&island_defs, &regular_defs, Path::new("components"));
        assert!(css.is_empty());
        assert!(js.is_empty());
    }

    #[test]
    fn regular_asset_stems_returns_nested_stems() {
        let dir = temp_dir();
        let html_path = dir.join("components/about/team.html");
        write_file(&html_path, "<span>Team</span>");
        write_file(&html_path.with_extension("css"), "span { color: red; }");
        write_file(&html_path.with_extension("js"), "console.log('team');");

        let def = Rc::new(ComponentDef {
            path: html_path.clone(),
            tag: "team".to_string(),
            template: Template {
                origin: html_path,
                roots: Vec::new(),
                imports: BTreeMap::new(),
                props: Vec::new(),
            },
            versioned: false,
            root: dir.join("components/about"),
            default_version: None,
        });

        let mut regular_defs = BTreeMap::new();
        regular_defs.insert("team".to_string(), def);

        let (css, js) =
            regular_asset_stems(&BTreeMap::new(), &regular_defs, &dir.join("components"));
        assert!(css.contains_key("about/team"));
        assert!(js.contains_key("about/team"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inject_component_assets_inserts_tags() {
        let mut css = BTreeSet::new();
        css.insert("button".to_string());
        let mut js = BTreeSet::new();
        js.insert("card".to_string());

        let output = inject_component_assets(
            "<!DOCTYPE html><html><head></head><body></body></html>",
            &css,
            &js,
            "/components/",
        );

        assert!(output.contains(r#"href="/components/button.css""#));
        assert!(output.contains(r#"src="/components/card.js""#));
    }

    #[test]
    fn inject_component_assets_uses_nested_stems() {
        let mut css = BTreeSet::new();
        css.insert("about/team".to_string());

        let output = inject_component_assets(
            "<!DOCTYPE html><html><head></head><body></body></html>",
            &css,
            &BTreeSet::new(),
            "/components/",
        );

        assert!(output.contains(r#"href="/components/about/team.css""#));
    }

    fn temp_dir() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-component-assets-tests-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }
}
