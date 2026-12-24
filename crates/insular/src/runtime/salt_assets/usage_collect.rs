//! Extraction of salt feature usage from rendered HTML and `mrk` nodes.

use super::inject::decode_html_entities;
use super::*;

/// Scan rendered HTML for `data-insular-salt-*` attributes and `:bridge`
/// bindings, collecting the client features that must be included in the salt
/// bundle.
pub fn collect_usage(html: &str) -> SaltUsage {
    let mut usage = SaltUsage::default();
    let prefix = "data-insular-salt-";
    let mut start = 0;

    while let Some(pos) = html[start..].find(prefix) {
        let attr_start = start + pos;
        let value_start = attr_start + html[attr_start..].find('=').unwrap_or(0);
        let after_eq = value_start + 1;
        let quote = html[after_eq..].chars().next();

        let Some(quote) = quote else {
            start = after_eq;
            continue;
        };

        let value_inner_start = after_eq + 1;
        let Some(end) = html[value_inner_start..].find(quote) else {
            start = after_eq;
            continue;
        };

        let value = decode_html_entities(&html[value_inner_start..value_inner_start + end]);

        if let Ok(Value::Map(obj)) = insular_core::json::decode(&value) {
            collect_usage_from_object(&obj, &mut usage);
        }
        start = value_inner_start + end + 1;
    }

    if contains_bridge_binding(html) {
        usage.bridge_links = true;
    }

    if html.contains("data-insular-bridge-stream") {
        usage.bridge_stream = true;
    }

    usage
}

/// Collect salt usage from a rendered `mrk::Node` tree.
pub fn collect_usage_from_nodes(nodes: &[mrk::Node]) -> SaltUsage {
    let mut usage = SaltUsage::default();

    for node in nodes {
        collect_usage_from_node(node, &mut usage);
    }
    usage
}

fn collect_usage_from_node(node: &mrk::Node, usage: &mut SaltUsage) {
    let mrk::Node::Element(el) = node else {
        return;
    };

    for attr in &el.attributes {
        if let Some(obj) = salt_usage_object(attr) {
            collect_usage_from_object(&obj, usage);
        }

        if is_bridge_binding_key(attr.key.as_str()) {
            usage.bridge_links = true;
        }

        if attr.key.as_str() == "data-insular-bridge-stream" {
            usage.bridge_stream = true;
        }
    }

    for child in &el.children {
        collect_usage_from_node(child, usage);
    }
}

fn contains_bridge_binding(html: &str) -> bool {
    html.contains("data-insular-bridge-link") || html.contains("data-insular-bridge-form")
}

fn is_bridge_binding_key(key: &str) -> bool {
    key == "data-insular-bridge-link" || key == "data-insular-bridge-form"
}

fn salt_usage_object(attr: &mrk::Attribute) -> Option<BTreeMap<String, Value>> {
    if !attr.key.as_str().starts_with("data-insular-salt-") {
        return None;
    }

    let mrk::AttributeType::KeyValue(value) = &attr.attr else {
        return None;
    };

    let Ok(Value::Map(obj)) = insular_core::json::decode(value.as_ref()) else {
        return None;
    };

    Some(obj)
}

fn collect_usage_from_object(obj: &BTreeMap<String, Value>, usage: &mut SaltUsage) {
    if let Some(Value::List(m)) = obj.get("m") {
        for modifier in m.iter().filter_map(value_str) {
            usage.modifiers.insert(modifier.to_string());
        }
    }

    let Some(Value::List(a)) = obj.get("a") else {
        return;
    };

    if let Some(Value::Str(first)) = a.first() {
        usage.actions.insert(first.to_string());
    }

    for arg in a.iter().skip(1) {
        collect_arg_usage(arg, usage);
    }
}

fn value_str(value: &Value) -> Option<&str> {
    match value {
        Value::Str(s) => Some(s.as_ref()),
        _ => None,
    }
}

fn collect_arg_usage(arg: &Value, usage: &mut SaltUsage) {
    let Value::Map(obj) = arg else {
        return;
    };

    let Some(Value::Map(scope)) = obj.get("_salt_scope") else {
        return;
    };

    if let Some(Value::Str(kind)) = scope.get("kind") {
        usage.scopes.insert(kind.to_string());
    }
}
