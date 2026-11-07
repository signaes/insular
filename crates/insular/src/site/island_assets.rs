//! Island asset helpers shared between site builds and the gallery server.
//!
//! This module collects island component definitions from analyzed templates,
//! generates client-side `view.js` modules from component markup, and injects
//! the `<link>` and `<script>` tags needed to hydrate islands at runtime.
//!
//! Sibling `.ts` files are preferred over `.js` and transpiled to JavaScript
//! before being emitted.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::{ComponentDef, Node, Template};

pub use crate::site::component_assets::SiblingJs;
pub use crate::site::js_view_codegen::{JsCodegenError, generate_view};

/// Embedded island runtime modules copied to `out/islands/` when a page uses
/// an island. These are generated from `js/runtime/src/` and checked in under
/// `js/runtime/dist/` so that `insular build` and `insular gallery` have no
/// runtime dependency on Deno or Node.
const RUNTIME_JS: &str = include_str!("../../../../js/runtime/dist/runtime.js");
const VDOM_JS: &str = include_str!("../../../../js/runtime/dist/vdom.js");
const EXPR_JS: &str = include_str!("../../../../js/runtime/dist/expr.js");
const DIFFPATCH_JS: &str = include_str!("../../../../js/runtime/dist/diffpatch.js");
const ISLAND_JS: &str = include_str!("../../../../js/runtime/dist/island.js");

/// All runtime modules as `(filename, content)` pairs.
pub const RUNTIME_MODULES: &[(&str, &[u8])] = &[
    ("runtime.js", RUNTIME_JS.as_bytes()),
    ("vdom.js", VDOM_JS.as_bytes()),
    ("expr.js", EXPR_JS.as_bytes()),
    ("diffpatch.js", DIFFPATCH_JS.as_bytes()),
    ("island.js", ISLAND_JS.as_bytes()),
];

/// Recursively collect island component definitions from a template.
///
/// The returned map keys are the island names assigned via `:island="name"`.
/// Definitions are shared via `Rc` because the same island can be referenced
/// from multiple call sites.
pub fn collect_island_defs(template: &Template) -> BTreeMap<String, Rc<ComponentDef>> {
    let mut out = BTreeMap::new();
    collect_island_defs_from_template(template, &mut out);
    out
}

fn collect_island_defs_from_template(
    template: &Template,
    out: &mut BTreeMap<String, Rc<ComponentDef>>,
) {
    for root in &template.roots {
        collect_island_defs_from_node(root, out);
    }
}

fn collect_island_defs_from_node(node: &Node, out: &mut BTreeMap<String, Rc<ComponentDef>>) {
    match node {
        Node::Element(el) => {
            for child in &el.children {
                collect_island_defs_from_node(child, out);
            }
        }
        Node::Component(call) => {
            if let Some(name) = &call.island {
                out.insert(name.clone(), call.def.clone());
            }
            collect_island_defs_from_template(&call.def.template, out);
            for child in &call.default_slot {
                collect_island_defs_from_node(child, out);
            }
            for children in call.named_slots.values() {
                for child in children {
                    collect_island_defs_from_node(child, out);
                }
            }
        }
        _ => {}
    }
}

/// Scan rendered HTML for `data-insular-island="name"` attributes.
pub fn collect_island_names(html: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let prefix = "data-insular-island=\"";
    let mut start = 0;

    while let Some(pos) = html[start..].find(prefix) {
        let value_start = start + pos + prefix.len();
        if let Some(end) = html[value_start..].find('"') {
            let name = &html[value_start..value_start + end];
            names.insert(name.to_string());
            start = value_start + end + 1;
        } else {
            start = value_start;
        }
    }

    names
}

/// Collect island names from a rendered `mrk::Node` tree.
pub fn collect_island_names_from_nodes(nodes: &[mrk::Node]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for node in nodes {
        collect_island_names_from_node(node, &mut names);
    }
    names
}

fn collect_island_names_from_node(node: &mrk::Node, names: &mut BTreeSet<String>) {
    let mrk::Node::Element(el) = node else {
        return;
    };

    for attr in &el.attributes {
        if attr.key == "data-insular-island" {
            if let mrk::AttributeType::KeyValue(_, value) = &attr.attr {
                names.insert(value.to_string());
            }
        }
    }

    for child in &el.children {
        collect_island_names_from_node(child, names);
    }
}

/// Inject island `<link>` and `<script>` tags into a rendered page.
///
/// `base_path` is the URL prefix for island assets (e.g. `/islands/` or
/// `/__gallery_islands/`). It must end with a slash.
pub fn inject_island_assets(
    html: &str,
    names: &BTreeSet<String>,
    with_css: &BTreeSet<String>,
    with_js: &BTreeSet<String>,
    base_path: &str,
) -> String {
    let mut css_links = String::new();
    for name in names {
        if with_css.contains(name) {
            css_links.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{base_path}{name}.css\">\n"
            ));
        }
    }

    let mut js_tags = String::new();
    for name in names {
        if with_js.contains(name) {
            js_tags.push_str(&format!(
                "<script type=\"module\" src=\"{base_path}{name}.js\"></script>\n"
            ));
        }
    }
    js_tags.push_str("<script type=\"module\">\n");
    js_tags.push_str("  import { mountAll } from \"@insular/runtime\";\n");
    js_tags.push_str(&format!(
        "  mountAll(document, document, \"{base_path}\");\n"
    ));
    js_tags.push_str("</script>\n");

    let import_map = format!(
        r#"<script type="importmap">
{{
  "imports": {{
    "@insular/runtime": "{base_path}runtime.js"
  }}
}}
</script>
"#
    );

    let mut result = html.to_string();

    let head_insertion = format!("{import_map}{css_links}");
    if let Some(pos) = result.to_ascii_lowercase().find("</head>") {
        result.insert_str(pos, &head_insertion);
    } else {
        result.insert_str(0, &head_insertion);
    }

    let body_lower = result.to_ascii_lowercase();
    if let Some(pos) = body_lower.find("</body>") {
        result.insert_str(pos, &js_tags);
    } else {
        result.push_str(&js_tags);
    }

    result
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn collect_island_names_finds_attributes() {
        let html =
            r#"<div data-insular-island="cart"><span data-insular-island="user"></span></div>"#;
        let names = collect_island_names(html);

        assert_eq!(names.len(), 2);
        assert!(names.contains("cart"));
        assert!(names.contains("user"));
    }

    #[test]
    fn inject_island_assets_uses_base_path() {
        let mut names = BTreeSet::new();
        names.insert("cart".to_string());

        let mut with_css = BTreeSet::new();
        with_css.insert("cart".to_string());

        let mut with_js = BTreeSet::new();
        with_js.insert("cart".to_string());

        let output = inject_island_assets(
            "<!DOCTYPE html><html><head></head><body></body></html>",
            &names,
            &with_css,
            &with_js,
            "/__gallery_islands/",
        );

        assert!(output.contains(r#"href="/__gallery_islands/cart.css""#));
        assert!(output.contains(r#"src="/__gallery_islands/cart.js""#));
        assert!(output.contains(r#""@insular/runtime": "/__gallery_islands/runtime.js""#));
        assert!(output.contains(r#"mountAll(document, document, "/__gallery_islands/")"#));
    }

    #[test]
    fn island_name_for_uses_file_stem() {
        assert_eq!(
            island_name_for(Path::new("components/cart/cart.html")),
            Some("cart".to_string())
        );
        assert_eq!(
            island_name_for(Path::new("button.html")),
            Some("button".to_string())
        );
    }

    #[test]
    fn collect_island_names_from_nodes_finds_attributes() {
        let nodes = vec![mrk::Node::Element(mrk::Element {
            name: std::borrow::Cow::Borrowed("div"),
            attributes: vec![
                mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-island"))
                    .value("cart"),
            ],
            children: vec![mrk::Node::Element(mrk::Element {
                name: std::borrow::Cow::Borrowed("span"),
                attributes: vec![
                    mrk::Attribute::new(std::borrow::Cow::Borrowed("data-insular-island"))
                        .value("user"),
                ],
                children: vec![],
            })],
        })];

        let names = collect_island_names_from_nodes(&nodes);
        assert_eq!(names.len(), 2);
        assert!(names.contains("cart"));
        assert!(names.contains("user"));
    }
}
