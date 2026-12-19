//! Conditional `:if` / `:else-if` / `:else` branch rendering.

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::eval_with_functions;
use crate::template::ast::{AnalyzedSlots, ComponentCall, Directive, Element, Node};

use super::Context;
use super::component::render_component;
use super::element::render_element;

enum Branch<'a> {
    Element(&'a Element),
    Component(&'a ComponentCall),
}

pub(super) fn is_else_element(el: &Element) -> bool {
    el.has_directive("else-if") || el.has_directive("else")
}

pub(super) fn is_else_component(call: &ComponentCall) -> bool {
    call.directives
        .iter()
        .any(|d| matches!(d, Directive::ElseIf(_) | Directive::Else))
}

fn has_else_directive(call: &ComponentCall) -> bool {
    call.directives.iter().any(|d| matches!(d, Directive::Else))
}

fn branch_nodes(nodes: &[Node], start: usize) -> Vec<Branch<'_>> {
    let mut branches = Vec::new();
    let mut index = start;

    while index < nodes.len() {
        let (branch, ends_chain) = match &nodes[index] {
            Node::Element(el) if index == start || is_else_element(el) => {
                (Branch::Element(el), el.has_directive("else"))
            }
            Node::Component(call) if index == start || is_else_component(call) => {
                (Branch::Component(call), has_else_directive(call))
            }
            _ => break,
        };

        branches.push(branch);

        if ends_chain {
            break;
        }

        index += 1;
    }

    branches
}

pub(super) fn branch_len(nodes: &[Node], start: usize) -> usize {
    branch_nodes(nodes, start).len()
}

fn directives_are_truthy(
    directives: &[Directive],
    props: &BTreeMap<String, Value>,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> bool {
    directives
        .iter()
        .find_map(|d| match d {
            Directive::If(expr) | Directive::ElseIf(expr) => Some(expr),
            _ => None,
        })
        .map(|expr| eval_with_functions(expr, props, locals, ctx.functions).is_truthy())
        .unwrap_or(false)
}

pub(super) fn render_branch(
    out: &mut Vec<mrk::Node>,
    nodes: &[Node],
    start: usize,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) {
    for branch in branch_nodes(nodes, start) {
        let active = match &branch {
            Branch::Element(el) => {
                el.has_directive("else")
                    || directives_are_truthy(&el.directives, props, locals, ctx)
            }
            Branch::Component(call) => {
                has_else_directive(call)
                    || directives_are_truthy(&call.directives, props, locals, ctx)
            }
        };

        if !active {
            continue;
        }

        match branch {
            Branch::Element(el) => {
                if let Some(rendered) = render_element(el, props, slots, locals, ctx) {
                    out.push(rendered);
                }
            }
            Branch::Component(call) => {
                out.extend(render_component(call, props, slots, locals, ctx));
            }
        }
        break;
    }
}
