//! Rendering of the built-in `<motion>` component.

use std::collections::BTreeMap;

use crate::Value;
use crate::template::ast::{AnalyzedSlots, ComponentCall};
use crate::template::motion;

use super::Context;
use super::attribute::{ResolvedAttributeValue, render_attribute_value};
use super::component::prop_value;
use super::node::render_node_list;

pub(super) fn render_motion(
    call: &ComponentCall,
    props: &BTreeMap<String, Value>,
    outer_slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let component_props = resolve_props(call, props, locals, ctx);
    let children = render_node_list(&call.default_slot, props, outer_slots, locals, ctx);
    let forwarded: Vec<(&str, Option<mrk::Attribute>)> = call
        .forwarded
        .iter()
        .map(|attr| {
            (
                attr.name.as_str(),
                resolve_forwarded(attr.name.as_str(), &attr.value, props, locals, ctx),
            )
        })
        .collect();

    vec![motion::render_element_with_mode(
        &component_props,
        children,
        &forwarded,
        ctx.motion_styles,
    )]
}

fn resolve_props(
    call: &ComponentCall,
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> BTreeMap<String, Value> {
    let mut resolved = BTreeMap::new();

    for (name, chunks) in &call.props {
        if let Some(value) = prop_value(chunks, props, locals, ctx) {
            resolved.insert(name.clone(), value);
        }
    }

    resolved
}

fn resolve_forwarded(
    name: &str,
    chunks: &[crate::template::ast::AttrChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<mrk::Attribute> {
    match render_attribute_value(name, chunks, props, locals, ctx) {
        ResolvedAttributeValue::Omit => None,
        ResolvedAttributeValue::Bare => Some(mrk::Attribute::new(std::borrow::Cow::Owned(
            name.to_string(),
        ))),
        ResolvedAttributeValue::String(value) => {
            Some(mrk::Attribute::new(std::borrow::Cow::Owned(name.to_string())).value(value))
        }
    }
}
