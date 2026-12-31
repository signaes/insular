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
    match render_attribute_value(&attr.name, &attr.value, props, locals, ctx) {
        ResolvedAttributeValue::Omit => None,
        ResolvedAttributeValue::Bare => Some(mrk::Attribute::new(Cow::Owned(attr.name.clone()))),
        ResolvedAttributeValue::String(text) => {
            Some(mrk::Attribute::new(Cow::Owned(attr.name.clone())).value(text))
        }
    }
}

pub(super) fn render_attribute_value(
    attr_name: &str,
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
                return value_to_attribute(attr_name, &value);
            }
        }
    }

    let mut text = String::new();

    for chunk in chunks {
        match chunk {
            AttrChunk::Static(s) => text.push_str(s),
            AttrChunk::Expr(expr) => {
                let value = eval_with_functions(expr, props, locals, ctx.functions);
                text.push_str(&text_value(attr_name, &value));
            }
        }
    }

    ResolvedAttributeValue::String(text)
}

fn value_to_attribute(attr_name: &str, value: &Value) -> ResolvedAttributeValue {
    match value {
        Value::Null => ResolvedAttributeValue::Omit,
        Value::Bool(false) => ResolvedAttributeValue::Omit,
        Value::Bool(true) => ResolvedAttributeValue::Bare,
        Value::Int(n) => ResolvedAttributeValue::String(n.to_string()),
        Value::Float(f) => ResolvedAttributeValue::String(f.to_string()),
        Value::Str(s) => ResolvedAttributeValue::String(s.to_string()),
        Value::List(_) | Value::Map(_) if attr_name == "class" => {
            ResolvedAttributeValue::String(normalize_class(value))
        }
        Value::List(_) | Value::Map(_) => ResolvedAttributeValue::String(value.to_json()),
    }
}

fn text_value(attr_name: &str, value: &Value) -> String {
    if attr_name == "class" && matches!(value, Value::List(_) | Value::Map(_)) {
        return normalize_class(value);
    }

    value.to_text()
}

fn normalize_class(value: &Value) -> String {
    let mut names = Vec::new();
    collect_class_names(value, &mut names);
    names.join(" ")
}

fn collect_class_names(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::Str(name) if !name.is_empty() => names.push(name.to_string()),
        Value::List(items) => {
            for item in items {
                collect_class_names(item, names);
            }
        }
        Value::Map(entries) => {
            for (name, condition) in entries {
                if !name.is_empty() && condition.is_truthy() {
                    names.push(name.clone());
                }
            }
        }
        _ => {}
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
