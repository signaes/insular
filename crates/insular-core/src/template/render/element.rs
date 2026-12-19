//! Rendering of plain elements, their attributes, text, and bridge attributes.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::Value;
use crate::expr::eval_with_functions;
use crate::json;
use crate::template::ast::{AnalyzedSlots, Directive, Element, TextChunk};

use super::Context;
use super::attribute::build_attribute_with_locals;
use super::node::render_nodes_with_locals;
use super::salt::build_salt_attribute;

pub(super) fn render_element(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Node> {
    if el.name == "template" {
        return Some(mrk::Node::Element(mrk::Element {
            name: Cow::Owned(el.local_name.clone()),
            attributes: Vec::new(),
            children: render_nodes_with_locals(&el.children, props, slots, locals, ctx),
        }));
    }

    if let Some(Directive::Html(expr)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::Html(_)))
    {
        let mut element = build_element_with_locals(el, props, slots, locals, ctx);
        element.children = vec![mrk::Node::Raw(
            eval_with_functions(expr, props, locals, ctx.functions)
                .to_text()
                .into(),
        )];
        return Some(mrk::Node::Element(element));
    }

    Some(mrk::Node::Element(build_element_with_locals(
        el, props, slots, locals, ctx,
    )))
}

pub(super) fn build_element_with_locals(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> mrk::Element {
    let mut attributes = Vec::new();

    for attr in &el.attributes {
        if let Some(mrk_attr) = build_attribute_with_locals(attr, props, locals, ctx) {
            attributes.push(mrk_attr);
        }
    }

    for binding in &el.salt {
        attributes.push(build_salt_attribute(binding));
    }

    if let Some(Directive::Bridge(value)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::Bridge(_)))
    {
        let attr_name = match el.name.as_str() {
            "a" => "data-insular-bridge-link",
            _ => "data-insular-bridge-form",
        };
        attributes.push(
            mrk::Attribute::new(Cow::Owned(attr_name.to_string()))
                .value(bridge_directive_value(value)),
        );
    }

    if let Some(Directive::BridgeStream(url)) = el
        .directives
        .iter()
        .find(|d| matches!(d, Directive::BridgeStream(_)))
    {
        attributes.push(
            mrk::Attribute::new(Cow::Owned("data-insular-bridge-stream".to_string()))
                .value(url.clone()),
        );
    }

    mrk::Element {
        name: Cow::Owned(el.local_name.clone()),
        attributes,
        children: render_nodes_with_locals(&el.children, props, slots, locals, ctx),
    }
}

fn bridge_directive_value(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return "{}".to_string();
    }

    if trimmed.starts_with('{') {
        return trimmed.to_string();
    }

    let mut map = BTreeMap::new();
    map.insert(
        "target".to_string(),
        crate::Value::from(trimmed.to_string()),
    );
    json::encode(&crate::Value::Map(map))
}

pub(super) fn render_text_with_locals(
    chunks: &[TextChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Node> {
    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            TextChunk::Static(s) => text.push_str(s),
            TextChunk::Expr(expr) => {
                text.push_str(&eval_with_functions(expr, props, locals, ctx.functions).to_text())
            }
        }
    }

    if is_empty_static_text(&text, chunks) {
        None
    } else {
        Some(mrk::Node::Text(text.into()))
    }
}

fn is_empty_static_text(text: &str, chunks: &[TextChunk]) -> bool {
    text.is_empty() && chunks.iter().all(|c| matches!(c, TextChunk::Static(_)))
}
