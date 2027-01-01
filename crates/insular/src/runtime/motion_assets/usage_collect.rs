use std::collections::BTreeSet;
use std::path::PathBuf;

use insular_core::Value;
use insular_core::expr::Expr;
use insular_core::template::ast::{AttrChunk, BuiltinComponent, ComponentCall, Node, Template};
use insular_core::template::motion::canonical_prop_name;

use super::*;

/// Scan rendered HTML for `data-insular-motion` configs.
pub fn collect_usage(html: &str) -> MotionUsage {
    let Ok(parsed) = mrk_parse_html::parse_document(html) else {
        return MotionUsage::default();
    };
    let nodes: Vec<mrk::Node> = parsed.nodes.iter().map(mrk_parse_html::to_mrk).collect();

    collect_usage_from_nodes(&nodes)
}

/// Scan a rendered `mrk::Node` tree for motion configs.
pub fn collect_usage_from_nodes(nodes: &[mrk::Node]) -> MotionUsage {
    let mut usage = MotionUsage::default();

    for node in nodes {
        collect_usage_from_node(node, &mut usage);
    }

    usage
}

fn collect_usage_from_node(node: &mrk::Node, usage: &mut MotionUsage) {
    let mrk::Node::Element(el) = node else {
        return;
    };

    for attr in &el.attributes {
        if attr.key.as_str() != "data-insular-motion" {
            continue;
        }

        usage.features.insert(MotionFeature::Tween);

        if let mrk::AttributeType::KeyValue(value) = &attr.attr
            && let Ok(Value::Map(config)) = insular_core::json::decode(value.as_ref())
        {
            collect_config_usage(&config, usage);
        }
    }

    for child in &el.children {
        collect_usage_from_node(child, usage);
    }
}

/// Scan an analyzed template for built-in motion invocations.
pub fn collect_usage_from_template(template: &Template) -> MotionUsage {
    let mut usage = MotionUsage::default();
    let mut visited = BTreeSet::new();

    for node in &template.roots {
        collect_usage_from_template_node(node, &mut usage, &mut visited);
    }

    usage
}

fn collect_usage_from_template_node(
    node: &Node,
    usage: &mut MotionUsage,
    visited: &mut BTreeSet<PathBuf>,
) {
    match node {
        Node::Element(el) => {
            for child in &el.children {
                collect_usage_from_template_node(child, usage, visited);
            }
        }
        Node::Component(call) => {
            if call.def.builtin == Some(BuiltinComponent::Motion) {
                collect_motion_call(call, usage);
            } else if visited.insert(call.def.path.clone()) {
                for root in &call.def.template.roots {
                    collect_usage_from_template_node(root, usage, visited);
                }
            }

            for child in &call.default_slot {
                collect_usage_from_template_node(child, usage, visited);
            }

            for children in call.named_slots.values() {
                for child in children {
                    collect_usage_from_template_node(child, usage, visited);
                }
            }
        }
        _ => {}
    }
}

fn collect_motion_call(call: &ComponentCall, usage: &mut MotionUsage) {
    usage.features.insert(MotionFeature::Tween);

    for (name, chunks) in &call.props {
        match canonical_prop_name(name) {
            Some("exit") => {
                usage.features.insert(MotionFeature::Presence);
            }
            Some("whileHover" | "whileTap" | "whileFocus") => {
                usage.features.insert(MotionFeature::Gesture);
            }
            Some("pathDraw" | "pathFollow") => {
                usage.features.insert(MotionFeature::Path);
            }
            Some("transition") => collect_transition_usage(chunks, usage),
            _ => {}
        }
    }
}

fn collect_transition_usage(chunks: &[AttrChunk], usage: &mut MotionUsage) {
    let static_object = match chunks {
        [AttrChunk::Expr(Expr::Object(entries))] => Some(entries),
        _ => None,
    };

    let Some(entries) = static_object else {
        // A dynamic transition value may resolve to a spring at runtime.
        usage.features.insert(MotionFeature::Spring);
        return;
    };

    let spring = entries.contains_key("stiffness")
        || entries.contains_key("damping")
        || entries.contains_key("mass")
        || matches!(
            entries.get("type"),
            Some(Expr::Literal(Value::Str(kind))) if kind.as_ref() == "spring"
        );

    if spring {
        usage.features.insert(MotionFeature::Spring);
    }
}
