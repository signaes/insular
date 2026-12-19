//! Rendering of `<slot>` elements and caller-provided slot content.

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::eval_with_functions;
use crate::template::ast::{AnalyzedSlots, AttrChunk, Element, Node};

use super::Context;
use super::node::render_nodes_with_locals;

pub(super) fn render_slot(
    el: &Element,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let name = el
        .attributes
        .iter()
        .find(|attr| attr.name == "name")
        .and_then(|attr| attr.value.first())
        .map(|chunk| match chunk {
            AttrChunk::Static(s) => s.clone(),
            AttrChunk::Expr(expr) => {
                eval_with_functions(expr, props, locals, ctx.functions).to_text()
            }
        });

    let content = match name {
        Some(name) => slots.named.get(&name).cloned(),
        None => {
            if slots.default.is_empty() {
                None
            } else {
                Some(slots.default.clone())
            }
        }
    };

    let fallback = content.unwrap_or_else(|| el.children.clone());
    render_nodes_with_locals(&fallback, props, slots, locals, ctx)
}

pub(super) fn render_slot_content(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<Node> {
    render_nodes_with_locals(nodes, props, slots, locals, ctx)
        .into_iter()
        .map(Node::Raw)
        .collect()
}
