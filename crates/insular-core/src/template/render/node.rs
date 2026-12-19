//! Node traversal and per-node dispatch.

use std::collections::BTreeMap;

use crate::Value;
use crate::template::ast::{AnalyzedSlots, ComponentCall, Directive, Element, Node};

use super::Context;
use super::branch::{branch_len, is_else_component, is_else_element, render_branch};
use super::component::render_component;
use super::each::{EachSpec, render_component_each, render_each};
use super::element::{render_element, render_text_with_locals};
use super::slot::render_slot;

pub(super) fn render_node_list(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let mut out = Vec::new();
    let mut i = 0;

    while i < nodes.len() {
        let consumed = render_node_at(&mut out, nodes, i, props, slots, locals, ctx);
        i += consumed.unwrap_or(1);
    }

    out
}

pub(super) fn render_nodes_with_locals(
    nodes: &[Node],
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    render_node_list(nodes, props, slots, locals, ctx)
}

fn render_node_at(
    out: &mut Vec<mrk::Node>,
    nodes: &[Node],
    i: usize,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Option<usize> {
    let node = &nodes[i];

    match node {
        Node::Raw(raw) => out.push(raw.clone()),
        Node::Doctype(decl) => out.push(mrk::Node::Raw(decl.clone().into())),
        Node::Comment(content) => {
            out.push(mrk::Node::Raw(format!("<!--{content}-->").into()));
        }
        Node::Text(chunks) => {
            if let Some(text) = render_text_with_locals(chunks, props, locals, ctx) {
                out.push(text);
            }
        }
        Node::Element(el) => {
            if el.name == "slot" {
                out.extend(render_slot(el, props, slots, locals, ctx));
            } else if el.has_directive("if") {
                render_branch(out, nodes, i, props, slots, locals, ctx);
                return Some(branch_len(nodes, i));
            } else if is_else_element(el) {
                // These are consumed by the leading `:if`; skip silently.
                return Some(1);
            } else if let Some(each) = element_each(el) {
                out.extend(render_each(el, &each, props, slots, ctx));
            } else if let Some(node) = render_element(el, props, slots, locals, ctx) {
                out.push(node);
            }
        }
        Node::Component(call) => {
            if component_has_if(call) {
                render_branch(out, nodes, i, props, slots, locals, ctx);
                return Some(branch_len(nodes, i));
            } else if is_else_component(call) {
                return Some(1);
            } else if let Some(each) = component_each(call) {
                out.extend(render_component_each(
                    call, &each, props, slots, locals, ctx,
                ));
            } else {
                out.extend(render_component(call, props, slots, locals, ctx));
            }
        }
    }

    Some(1)
}

fn component_has_if(call: &ComponentCall) -> bool {
    call.directives
        .iter()
        .any(|d| matches!(d, Directive::If(_)))
}

fn element_each(el: &Element) -> Option<EachSpec<'_>> {
    el.directives.iter().find_map(|directive| match directive {
        Directive::Each {
            binding,
            index,
            expr,
        } => Some(EachSpec {
            binding,
            index: index.as_deref(),
            expr,
        }),
        _ => None,
    })
}

fn component_each(call: &crate::template::ast::ComponentCall) -> Option<EachSpec<'_>> {
    call.directives
        .iter()
        .find_map(|directive| match directive {
            Directive::Each {
                binding,
                index,
                expr,
            } => Some(EachSpec {
                binding,
                index: index.as_deref(),
                expr,
            }),
            _ => None,
        })
}
