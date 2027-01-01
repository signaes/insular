//! Per-page motion declaration stylesheet collection and generation.

use std::collections::BTreeMap;

use insular_core::Value;
use insular_core::template::motion::{motion_declarations, motion_style_id};

use crate::runtime::js_bundle::Fnv1a64;

/// Maximum raw size of a generated per-page motion stylesheet asset.
///
/// The generated rules are small declaration blocks keyed by the stable style
/// id; this budget guards against accidental growth or duplicate rules.
pub const MOTION_CSS_ASSET_BUDGET: usize = 2048;

/// Generated motion declaration rules keyed by stable style id.
///
/// Rules are kept in sorted id order so CSS output and asset hashes are
/// deterministic across builds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MotionStyles {
    rules: BTreeMap<String, String>,
}

impl MotionStyles {
    /// Return `true` when no motion declarations were collected.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Return the number of distinct rules.
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Render the deterministic stylesheet rules sorted by id.
    pub fn css(&self) -> String {
        self.rules
            .iter()
            .map(|(id, declarations)| {
                format!("[data-insular-motion-style=\"{id}\"]{{{declarations}}}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Return a stable hash of the generated stylesheet content.
    pub fn hash(&self) -> String {
        let css = self.css();
        let mut hasher = Fnv1a64::new();
        hasher.write(css.as_bytes());
        format!("{:016x}", hasher.finish())
    }
}

/// Return the deterministic per-page stylesheet asset file name.
pub fn styles_name(styles: &MotionStyles) -> String {
    format!("motion-{}.css", styles.hash())
}

/// Scan a rendered `mrk::Node` tree for stylesheet-mode motion declarations.
pub fn collect_styles_from_nodes(nodes: &[mrk::Node]) -> MotionStyles {
    let mut styles = MotionStyles::default();

    for node in nodes {
        collect_styles_from_node(node, &mut styles);
    }

    styles
}

fn collect_styles_from_node(node: &mrk::Node, styles: &mut MotionStyles) {
    let mrk::Node::Element(el) = node else {
        return;
    };

    collect_styles_from_element(el, styles);

    for child in &el.children {
        collect_styles_from_node(child, styles);
    }
}

fn collect_styles_from_element(el: &mrk::Element, styles: &mut MotionStyles) {
    if !has_motion_style_attribute(el) {
        return;
    }

    let Some(Value::Map(config)) = config_attribute(el) else {
        return;
    };
    let declarations = motion_declarations(&config, el.name.as_str());

    if declarations.is_empty() {
        return;
    }

    let block = declarations.join(";");
    styles.rules.entry(motion_style_id(&block)).or_insert(block);
}

fn has_motion_style_attribute(el: &mrk::Element) -> bool {
    el.attributes
        .iter()
        .any(|attribute| attribute.key.as_str() == "data-insular-motion-style")
}

fn config_attribute(el: &mrk::Element) -> Option<Value> {
    let attribute = el
        .attributes
        .iter()
        .find(|attribute| attribute.key.as_str() == "data-insular-motion")?;
    let mrk::AttributeType::KeyValue(value) = &attribute.attr else {
        return None;
    };

    insular_core::json::decode(value.as_ref()).ok()
}

/// Scan rendered HTML for stylesheet-mode motion declarations.
pub fn collect_styles_from_html(html: &str) -> MotionStyles {
    let Ok(parsed) = mrk_parse_html::parse_document(html) else {
        return MotionStyles::default();
    };
    let nodes: Vec<mrk::Node> = parsed.nodes.iter().map(mrk_parse_html::to_mrk).collect();

    collect_styles_from_nodes(&nodes)
}
