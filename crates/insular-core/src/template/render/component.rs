//! Rendering of component calls, forwarded attributes, stamps, and islands.

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::eval_with_functions;
use crate::template::ast::{AnalyzedSlots, AttrChunk, Attribute, BuiltinComponent, ComponentCall};

use super::Context;
use super::attribute::{
    ResolvedAttributeValue, get_attribute_value, render_attribute_value, set_attribute,
};
use super::motion::render_motion;
use super::node::render_node_list;
use super::slot::render_slot_content;

pub(super) fn render_component(
    call: &ComponentCall,
    props: &BTreeMap<String, Value>,
    outer_slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    if call.def.builtin == Some(BuiltinComponent::Motion) {
        return render_motion(call, props, outer_slots, locals, ctx);
    }

    let mut component_props = BTreeMap::new();

    for (name, chunks) in &call.props {
        if let Some(value) = prop_value(chunks, props, locals, ctx) {
            component_props.insert(name.clone(), value);
        }
    }

    // `state` is reserved in island props: the effective server state (an
    // explicit invocation prop or the component default) seeds TSX island
    // hydration from `data-insular-props`.
    if let Some(state) = &call.def.default_state {
        component_props
            .entry("state".to_string())
            .or_insert_with(|| state.clone());
    }

    let component_slots = AnalyzedSlots {
        default: render_slot_content(&call.default_slot, props, outer_slots, locals, ctx),
        named: call
            .named_slots
            .iter()
            .map(|(name, nodes)| {
                (
                    name.clone(),
                    render_slot_content(nodes, props, outer_slots, locals, ctx),
                )
            })
            .collect(),
    };

    let mut rendered = render_node_list(
        &call.def.template.roots,
        &component_props,
        &component_slots,
        &BTreeMap::new(),
        ctx,
    );

    if call.island.is_some() && needs_island_range(&rendered) {
        rendered = mark_island_range(rendered);
    }

    apply_forwarded(&mut rendered, &call.forwarded, props, locals, ctx);

    apply_component_stamp(
        &mut rendered,
        &call.def.tag,
        call.def.scope_class.as_deref(),
    );

    if let Some(island) = &call.island {
        apply_island(&mut rendered, island, &component_props);
    }

    rendered
}

pub(super) fn prop_value(
    chunks: &[AttrChunk],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<Value> {
    if chunks.len() == 1 {
        match &chunks[0] {
            AttrChunk::Static(s) if s.is_empty() => return Some(Value::Bool(true)),
            AttrChunk::Static(s) => return Some(Value::from(s.clone())),
            AttrChunk::Expr(expr) => {
                return Some(eval_with_functions(expr, props, locals, ctx.functions));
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

    Some(Value::from(text))
}

fn apply_forwarded(
    nodes: &mut [mrk::Node],
    forwarded: &[Attribute],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) {
    for node in nodes {
        if let mrk::Node::Element(el) = node {
            for attr in forwarded {
                let value = render_attribute_value(&attr.name, &attr.value, props, locals, ctx);
                apply_forwarded_value(el, &attr.name, value);
            }
        }
    }
}

pub(super) fn apply_forwarded_value(
    el: &mut mrk::Element,
    name: &str,
    value: ResolvedAttributeValue,
) {
    match value {
        ResolvedAttributeValue::Omit => {
            super::attribute::remove_attribute(el, name);
        }
        ResolvedAttributeValue::Bare => {
            set_attribute(el, name, None);
        }
        ResolvedAttributeValue::String(value) => match name {
            "class" => {
                let merged = match get_attribute_value(el, "class") {
                    Some(existing) if !existing.is_empty() => format!("{existing} {value}"),
                    _ => value,
                };
                set_attribute(el, "class", Some(merged));
            }
            "style" => {
                let merged = match get_attribute_value(el, "style") {
                    Some(existing) if !existing.is_empty() => format!("{existing}; {value}"),
                    _ => value,
                };
                set_attribute(el, "style", Some(merged));
            }
            _ => {
                set_attribute(el, name, Some(value));
            }
        },
    }
}

const ISLAND_RANGE_START: &str = "<!--insular-island-->";
const ISLAND_RANGE_END: &str = "<!--/insular-island-->";

fn needs_island_range(nodes: &[mrk::Node]) -> bool {
    let mut significant = nodes.iter().filter(|node| match node {
        mrk::Node::Text(text) => !text.trim().is_empty(),
        _ => true,
    });
    let single_element =
        matches!(significant.next(), Some(mrk::Node::Element(_))) && significant.next().is_none();

    !single_element
}

fn mark_island_range(nodes: Vec<mrk::Node>) -> Vec<mrk::Node> {
    let mut marked = Vec::with_capacity(nodes.len() + 2);

    marked.push(mrk::Node::Raw(std::borrow::Cow::Borrowed(
        ISLAND_RANGE_START,
    )));
    marked.extend(nodes);
    marked.push(mrk::Node::Raw(std::borrow::Cow::Borrowed(ISLAND_RANGE_END)));
    marked
}

fn apply_island(nodes: &mut [mrk::Node], name: &str, props: &BTreeMap<String, Value>) {
    let json = Value::Map(props.clone()).to_json();

    for node in nodes {
        if let mrk::Node::Element(el) = node {
            set_attribute(el, "data-insular-island", Some(name.to_string()));
            set_attribute(el, "data-insular-props", Some(json.clone()));
        }
    }
}

fn apply_component_stamp(nodes: &mut [mrk::Node], tag: &str, scope_class: Option<&str>) {
    for node in nodes {
        let mrk::Node::Element(el) = node else {
            continue;
        };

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
