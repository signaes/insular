//! Rendering and mutation of HTML attributes.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::Value;
use crate::expr::eval_with_functions;
use crate::template::ast::{AttrChunk, Attribute};

use super::Context;

pub(super) enum AttributeValue {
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
        AttributeValue::Omit => None,
        AttributeValue::Bare => Some(mrk::Attribute::new(Cow::Owned(attr.name.clone()))),
        AttributeValue::String(text) => {
            Some(mrk::Attribute::new(Cow::Owned(attr.name.clone())).value(text))
        }
    }
}

pub(super) fn render_attribute_value(
    chunks: &[AttrChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> AttributeValue {
    if chunks.is_empty() {
        return AttributeValue::Omit;
    }

    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => return AttributeValue::Bare,
            AttrChunk::Static(s) => return AttributeValue::String(s.clone()),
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

    AttributeValue::String(text)
}

fn value_to_attribute(value: &Value) -> AttributeValue {
    match value {
        Value::Null => AttributeValue::Omit,
        Value::Bool(false) => AttributeValue::Omit,
        Value::Bool(true) => AttributeValue::Bare,
        Value::Int(n) => AttributeValue::String(n.to_string()),
        Value::Float(f) => AttributeValue::String(f.to_string()),
        Value::Str(s) => AttributeValue::String(s.to_string()),
        Value::List(_) | Value::Map(_) => AttributeValue::String(value.to_json()),
    }
}

pub(super) fn get_attribute_value(el: &mrk::Element, name: &str) -> Option<String> {
    el.attributes
        .iter()
        .find(|a| a.key == name)
        .map(|a| match &a.attr {
            mrk::AttributeType::KeyValue(_, value) => value.to_string(),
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
    el.attributes.retain(|a| a.key != name);
}
