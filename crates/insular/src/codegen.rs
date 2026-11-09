//! Helpers used by the `insular::components!` macro codegen.
//!
//! These functions are not part of the public API contract; they are
//! re-exported only so generated builder code can call them without
//! adding a dependency on `insular-core` from the generated crate.

use std::borrow::Cow;
use std::collections::BTreeMap;

use insular_core::json;
use insular_core::template::ast::{AttrChunk, Attribute as InsularAttribute, TextChunk};
use insular_core::template::salt::ast::{SaltArg, SaltBinding, ScopeKind};
use insular_core::{Props, Value};
use mrk::{Attribute, AttributeType, Element, Node, Renderable};

/// Convert an `insular` runtime value into an `mrk-components` prop value.
pub fn value_to_prop_type(value: &Value) -> mrk_components::PropType {
    match value {
        Value::Null => mrk_components::PropType::Null,
        Value::Bool(b) => mrk_components::PropType::Bool(*b),
        Value::Int(n) => {
            mrk_components::PropType::Number(mrk_components::Number::int(n.to_string()))
        }
        Value::Float(f) => {
            mrk_components::PropType::Number(mrk_components::Number::float(f.to_string()))
        }
        Value::Str(s) => mrk_components::PropType::String(s.clone()),
        Value::List(items) => {
            mrk_components::PropType::List(items.iter().map(value_to_prop_type).collect())
        }
        Value::Map(map) => mrk_components::PropType::Dictionary(
            map.iter()
                .map(|(k, v)| (Cow::Owned(k.clone()), value_to_prop_type(v)))
                .collect(),
        ),
    }
}

/// Render a slice of `mrk` nodes to a single HTML string.
pub fn render_nodes(nodes: &[Node]) -> String {
    nodes.iter().map(Renderable::render).collect()
}

/// Evaluate an `insular` expression with no function registry.
pub fn eval_expr(expr: &insular_core::expr::Expr, props: &Props, locals: &Props) -> Value {
    insular_core::expr::eval(expr, props, locals)
}

/// Escape the five XML/HTML special characters.
fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Render text chunks to a string, escaping dynamic expression results.
pub fn render_text_string(chunks: &[TextChunk], props: &Props, locals: &Props) -> String {
    let mut out = String::new();
    for chunk in chunks {
        match chunk {
            TextChunk::Static(s) => out.push_str(s),
            TextChunk::Expr(expr) => {
                out.push_str(&escape_html(&eval_expr(expr, props, locals).to_text()));
            }
        }
    }
    out
}

/// Render text chunks to an `mrk::Node::Text` if non-empty.
pub fn render_text_node(chunks: &[TextChunk], props: &Props, locals: &Props) -> Option<Node> {
    let text = render_text_string(chunks, props, locals);
    if text.is_empty() && chunks.iter().all(|c| matches!(c, TextChunk::Static(_))) {
        return None;
    }
    Some(Node::Text(Cow::Owned(text)))
}

/// Render attribute chunks and produce the `mrk` attribute shape.
pub fn render_attribute(
    name: &str,
    chunks: &[AttrChunk],
    props: &Props,
    locals: &Props,
) -> Option<Attribute> {
    if chunks.is_empty() {
        return None;
    }

    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => {
                return Some(Attribute::new(Cow::Owned(name.to_string())));
            }
            AttrChunk::Static(s) => {
                return Some(Attribute::new(Cow::Owned(name.to_string())).value(s.clone()));
            }
            AttrChunk::Expr(expr) => {
                return value_to_attribute(name, &eval_expr(expr, props, locals));
            }
        }
    }

    let mut text = String::new();
    for chunk in chunks {
        match chunk {
            AttrChunk::Static(s) => text.push_str(s),
            AttrChunk::Expr(expr) => {
                text.push_str(&escape_html(&eval_expr(expr, props, locals).to_text()));
            }
        }
    }
    Some(Attribute::new(Cow::Owned(name.to_string())).value(text))
}

/// Convert an `insular` value into an `mrk` attribute (omit, bare, or
/// key-value), matching the interpreter semantics.
pub fn value_to_attribute(name: &str, value: &Value) -> Option<Attribute> {
    match value {
        Value::Null => None,
        Value::Bool(false) => None,
        Value::Bool(true) => Some(Attribute::new(Cow::Owned(name.to_string()))),
        Value::Int(n) => Some(Attribute::new(Cow::Owned(name.to_string())).value(n.to_string())),
        Value::Float(f) => Some(Attribute::new(Cow::Owned(name.to_string())).value(f.to_string())),
        Value::Str(s) => Some(Attribute::new(Cow::Owned(name.to_string())).value(s.clone())),
        Value::List(_) | Value::Map(_) => {
            Some(Attribute::new(Cow::Owned(name.to_string())).value(value.to_json()))
        }
    }
}

/// Apply forwarded attributes to every root element of a node list.
pub fn apply_forwarded(
    nodes: &mut [Node],
    forwarded: &[InsularAttribute],
    props: &Props,
    locals: &Props,
) {
    for node in nodes {
        if let Node::Element(el) = node {
            for attr in forwarded {
                if let Some(mrk_attr) = render_attribute(&attr.name, &attr.value, props, locals) {
                    apply_forwarded_value(el, mrk_attr);
                }
            }
        }
    }
}

fn apply_forwarded_value(el: &mut Element, attr: Attribute) {
    let name = attr.key.clone();
    remove_attribute(el, &name);

    match attr.attr {
        AttributeType::Bool => {
            set_attribute(el, &name, None);
        }
        AttributeType::KeyValue(_, value) => {
            if name == "class" {
                let merged = match get_attribute_value(el, "class") {
                    Some(existing) if !existing.is_empty() => format!("{existing} {value}"),
                    _ => value.to_string(),
                };
                set_attribute(el, &name, Some(merged));
            } else if name == "style" {
                let merged = match get_attribute_value(el, "style") {
                    Some(existing) if !existing.is_empty() => format!("{existing}; {value}"),
                    _ => value.to_string(),
                };
                set_attribute(el, &name, Some(merged));
            } else {
                set_attribute(el, &name, Some(value.to_string()));
            }
        }
    }
}

fn get_attribute_value(el: &Element, name: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|a| a.key == name)
        .map(|a| match &a.attr {
            AttributeType::KeyValue(_, value) => value.to_string(),
            AttributeType::Bool => String::new(),
        })
}

fn set_attribute(el: &mut Element, name: &str, value: Option<String>) {
    remove_attribute(el, name);

    let attr = match value {
        Some(value) => Attribute::new(Cow::Owned(name.to_string())).value(value),
        None => Attribute::new(Cow::Owned(name.to_string())),
    };
    el.attributes.push(attr);
}

fn remove_attribute(el: &mut Element, name: &str) {
    el.attributes.retain(|a| a.key != name);
}

/// Stamp island attributes on every root element of a node list.
pub fn apply_island(nodes: &mut [Node], name: &str, props: &Props) {
    let json = Value::Map(props.clone()).to_json();
    for node in nodes {
        if let Node::Element(el) = node {
            set_attribute(el, "data-insular-island", Some(name.to_string()));
            set_attribute(el, "data-insular-props", Some(json.clone()));
        }
    }
}

/// Stamp a component identifier and optional scope class on every root
/// element of a node list.
pub fn apply_component_stamp(nodes: &mut [Node], tag: &str, scope_class: Option<&str>) {
    for node in nodes {
        if let Node::Element(el) = node {
            set_attribute(el, "data-insular-component", Some(tag.to_string()));
            if let Some(class) = scope_class {
                let merged = match get_attribute_value(el, "class") {
                    Some(existing) if !existing.is_empty() => format!("{existing} {class}"),
                    _ => class.to_string(),
                };
                set_attribute(el, "class", Some(merged));
            }
        }
    }
}

/// Build a salt/bridge data attribute value from a raw directive string.
pub fn bridge_directive_value(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "{}".to_string();
    }
    if trimmed.starts_with('{') {
        return trimmed.to_string();
    }
    let mut map = BTreeMap::new();
    map.insert("target".to_string(), Value::from(trimmed.to_string()));
    json::encode(&Value::Map(map))
}

/// Build a JSON value for a salt binding.
pub fn salt_binding_value(binding: &SaltBinding) -> String {
    let m = Value::List(
        binding
            .modifiers
            .iter()
            .map(|s| Value::from(s.clone()))
            .collect(),
    );
    let f = Value::List(
        binding
            .filters
            .iter()
            .map(|s| Value::from(s.clone()))
            .collect(),
    );
    let mut a_items = Vec::new();
    if let Some(action) = &binding.action {
        a_items.push(Value::from(action.name.clone()));
        for arg in &action.args {
            a_items.push(salt_arg_value(arg));
        }
    }
    let a = Value::List(a_items);
    let mut map = BTreeMap::new();
    map.insert("m".to_string(), m);
    map.insert("f".to_string(), f);
    map.insert("a".to_string(), a);
    json::encode(&Value::Map(map))
}

fn salt_arg_value(arg: &SaltArg) -> Value {
    match arg {
        SaltArg::String(s) => Value::from(s.clone()),
        SaltArg::Strings(list) => {
            Value::List(list.iter().map(|s| Value::from(s.clone())).collect())
        }
        SaltArg::Object(s) => Value::from(s.clone()),
        SaltArg::Scope { kind, selector } => {
            let kind_str = match kind {
                ScopeKind::Parent => "parent",
                ScopeKind::Closest => "closest",
                ScopeKind::Children => "children",
                ScopeKind::Siblings => "siblings",
            };
            let mut scope = BTreeMap::new();
            scope.insert("kind".to_string(), Value::from(kind_str));
            if let Some(selector) = selector {
                scope.insert("selector".to_string(), Value::Str(selector.clone().into()));
            }
            let mut obj = BTreeMap::new();
            obj.insert("_salt_scope".to_string(), Value::Map(scope));
            Value::Map(obj)
        }
    }
}
