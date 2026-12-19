//! `:each` iteration over lists for elements and component calls.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::Value;
use crate::expr::{Expr, eval_with_functions};
use crate::template::ast::{AnalyzedSlots, Directive, Element};

use super::Context;
use super::component::render_component;
use super::element::build_element_with_locals;
use super::node::render_nodes_with_locals;

pub(super) struct EachSpec<'a> {
    pub(super) binding: &'a str,
    pub(super) index: Option<&'a str>,
    pub(super) expr: &'a Expr,
}

pub(super) fn render_each(
    el: &Element,
    each: &EachSpec,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let list = eval_with_functions(each.expr, props, &BTreeMap::new(), ctx.functions);
    let Value::List(items) = list else {
        return Vec::new();
    };

    let mut out = Vec::new();

    for (i, item) in items.into_iter().enumerate() {
        let mut locals = BTreeMap::new();
        locals.insert(each.binding.to_string(), item);

        if let Some(name) = each.index {
            locals.insert(name.to_string(), Value::Int(i as i64));
        }

        if let Some(node) = render_each_item(el, props, slots, &locals, ctx) {
            out.push(node);
        }
    }

    out
}

pub(super) fn render_component_each(
    call: &crate::template::ast::ComponentCall,
    each: &EachSpec,
    props: &BTreeMap<String, Value>,
    slots: &AnalyzedSlots,
    locals: &BTreeMap<String, Value>,
    ctx: &Context,
) -> Vec<mrk::Node> {
    let list = eval_with_functions(each.expr, props, locals, ctx.functions);
    let Value::List(items) = list else {
        return Vec::new();
    };

    let mut out = Vec::new();

    for (i, item) in items.into_iter().enumerate() {
        let mut iteration_locals = locals.clone();
        iteration_locals.insert(each.binding.to_string(), item);

        if let Some(name) = each.index {
            iteration_locals.insert(name.to_string(), Value::Int(i as i64));
        }
        out.extend(render_component(call, props, slots, &iteration_locals, ctx));
    }

    out
}

fn render_each_item(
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
