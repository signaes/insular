//! Rendering and mutation of HTML attributes.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::Value;
use crate::expr::eval_with_functions;
use crate::template::ast::{AttrChunk, Attribute};

use super::Context;

pub(super) enum ResolvedAttributeValue {
    Omit,
    Bare,
    String(String),
}

pub(super) fn build_attribute_with_locals(
    attr: &Attribute,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Attribute> {
    match render_attribute_value(&attr.value, props, locals, ctx) {
        ResolvedAttributeValue::Omit => None,
        ResolvedAttributeValue::Bare => Some(mrk::Attribute::new(Cow::Owned(attr.name.clone()))),
        ResolvedAttributeValue::String(text) => {
            Some(mrk::Attribute::new(Cow::Owned(attr.name.clone())).value(text))
        }
    }
}

pub(super) fn render_attribute_value(
    chunks: &[AttrChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> ResolvedAttributeValue {
    if chunks.is_empty() {
        return ResolvedAttributeValue::Omit;
    }

    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => return ResolvedAttributeValue::Bare,
            AttrChunk::Static(s) => return ResolvedAttributeValue::String(s.clone()),
            AttrChunk::Expr(expr) => {
                let value = eval_with_functions(expr, props, locals, ctx.functions);
                return value_to_attribute(&value);
            }
        }
    }

    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            AttrChunk::Static(s) => text.push_str(s),
            AttrChunk::Expr(expr) => {
                text.push_str(&eval_with_functions(expr, props, locals, ctx.functions).to_text())
            }
        }
    }

    ResolvedAttributeValue::String(text)
}

fn value_to_attribute(value: &Value) -> ResolvedAttributeValue {
    match value {
        Value::Null => ResolvedAttributeValue::Omit,
        Value::Bool(false) => ResolvedAttributeValue::Omit,
        Value::Bool(true) => ResolvedAttributeValue::Bare,
        Value::Int(n) => ResolvedAttributeValue::String(n.to_string()),
        Value::Float(f) => ResolvedAttributeValue::String(f.to_string()),
        Value::Str(s) => ResolvedAttributeValue::String(s.to_string()),
        Value::List(_) | Value::Map(_) => ResolvedAttributeValue::String(value.to_json()),
    }
}

pub(super) fn get_attribute_value(el: &mrk::Element, name: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|a| a.key.as_str() == name)
        .map(|a| match &a.attr {
            mrk::AttributeType::KeyValue(value) => value.to_string(),
            mrk::AttributeType::Bool => String::new(),
        })
}

pub(super) fn set_attribute(el: &mut mrk::Element, name: &str, value: Option<String>) {
    remove_attribute(el, name);

    let attr = match value {
        Some(value) => mrk::Attribute::new(Cow::Owned(name.to_string())).value(value),
        None => mrk::Attribute::new(Cow::Owned(name.to_string())),
    };

    el.attributes.push(attr);
}

pub(super) fn remove_attribute(el: &mut mrk::Element, name: &str) {
    el.attributes.retain(|a| a.key.as_str() != name);
}
