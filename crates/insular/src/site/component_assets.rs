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

/// Determine which regular component tags on a page need asset links.
///
/// Components that are also used as islands on the same page are excluded
/// because `island_assets` already links their siblings.
pub fn regular_asset_tags(
    island_defs: &BTreeMap<String, Rc<ComponentDef>>,
    regular_defs: &BTreeMap<String, Rc<ComponentDef>>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let island_paths: BTreeSet<&Path> = island_defs.values().map(|d| d.path.as_path()).collect();

    let mut css = BTreeSet::new();
    let mut js = BTreeSet::new();

    for (tag, def) in regular_defs {
        if island_paths.contains(def.path.as_path()) {
            continue;
        }
        let (css_path, js_asset) = sibling_assets(def);
        if css_path.is_some() {
            css.insert(tag.clone());
        }
        if js_asset.is_some() {
            js.insert(tag.clone());
        }
    }

    (css, js)
}

/// Inject regular component `<link>` and `<script>` tags into a rendered page.
///
/// `base_path` is the URL prefix for component assets (e.g. `/components/`).
/// It must end with a slash.
pub fn inject_component_assets(
    html: &str,
    css_tags: &BTreeSet<String>,
    js_tags: &BTreeSet<String>,
    base_path: &str,
) -> String {
    let mut css_links = String::new();
    for tag in css_tags {
        css_links.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{base_path}{tag}.css\">\n"
        ));
    }

    let mut js_scripts = String::new();
    for tag in js_tags {
        js_scripts.push_str(&format!("<script src=\"{base_path}{tag}.js\"></script>\n"));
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
    fn regular_asset_tags_excludes_island_defs() {
        let button = Rc::new(def_with_path("components/button.html"));
        let mut island_defs = BTreeMap::new();
        island_defs.insert("btn".to_string(), button.clone());

        let mut regular_defs = BTreeMap::new();
        regular_defs.insert("button".to_string(), button);

        let (css, js) = regular_asset_tags(&island_defs, &regular_defs);
        assert!(css.is_empty());
        assert!(js.is_empty());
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
}
