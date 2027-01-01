//! Component slot extraction and validation.

use std::collections::{BTreeMap, BTreeSet};

use crate::error::TemplateError;
use crate::template::ast::{AttrChunk, ComponentDef, Node, TextChunk};

use super::analyzer::Analyzer;

/// Default and named slot content extracted from a component invocation.
pub(super) type SlotContents = (Vec<Node>, BTreeMap<String, Vec<Node>>);

pub(super) fn validate_slots(
    analyzer: &mut Analyzer<'_, '_>,
    span: &mrk_parse_html::Span,
    default_slot: &[Node],
    named_slots: &BTreeMap<String, Vec<Node>>,
    def: &ComponentDef,
) {
    if def.builtin.is_some() {
        for name in named_slots.keys() {
            analyzer.diagnostics.push(analyzer.diagnostic(
                span,
                &format!("component `<{}>` has no `<slot name=\"{name}\">`", def.tag),
            ));
        }
        return;
    }

    let available = collect_slot_names(&def.template.roots);

    if has_unmatched_default_slot(default_slot, &available) {
        analyzer.diagnostics.push(analyzer.diagnostic(
            span,
            &format!("component `<{}>` has no default `<slot>`", def.tag),
        ));
    }

    for name in named_slots.keys() {
        if !available.contains(name.as_str()) {
            analyzer.diagnostics.push(analyzer.diagnostic(
                span,
                &format!("component `<{}>` has no `<slot name=\"{name}\">`", def.tag),
            ));
        }
    }
}

pub(super) fn extract_slots(
    analyzer: &mut Analyzer<'_, '_>,
    children: &[mrk_parse_html::Node],
) -> Result<SlotContents, TemplateError> {
    let mut default_slot = Vec::new();
    let mut named_slots: BTreeMap<String, Vec<Node>> = BTreeMap::new();

    let mut i = 0;

    while i < children.len() {
        if let Some((template_el, slot_attr)) = slot_template(&children[i]) {
            let slot_name = slot_attr.value.as_deref().unwrap_or_default().to_string();
            let slot_content = analyzer.analyze_children_flat(&template_el.children)?;
            named_slots.insert(slot_name, slot_content);
            i += 1;
            continue;
        }

        if let Some(node) = analyzer.analyze_node(&children[i])? {
            default_slot.push(node);
        }
        i += 1;
    }

    Ok((default_slot, named_slots))
}

impl<'a, 's> Analyzer<'a, 's> {
    fn analyze_children_flat(
        &mut self,
        nodes: &[mrk_parse_html::Node],
    ) -> Result<Vec<Node>, TemplateError> {
        let mut result = Vec::new();

        for node in nodes {
            if let Some(analyzed) = self.analyze_node(node)? {
                result.push(analyzed);
            }
        }

        Ok(result)
    }
}

fn collect_slot_names(nodes: &[Node]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();

    for node in nodes {
        match node {
            Node::Element(el) => {
                if el.name == "slot" {
                    let name = el
                        .attributes
                        .iter()
                        .find(|attr| attr.name == "name")
                        .and_then(|attr| attr.value.first())
                        .and_then(|chunk| match chunk {
                            AttrChunk::Static(s) => Some(s.clone()),
                            AttrChunk::Expr(_) => None,
                        });
                    names.insert(name.unwrap_or_else(|| "default".to_string()));
                }

                names.extend(collect_slot_names(&el.children));
            }
            Node::Component(call) => {
                names.extend(collect_slot_names(&call.default_slot));
                for content in call.named_slots.values() {
                    names.extend(collect_slot_names(content));
                }
            }
            Node::Raw(_) | Node::Doctype(_) | Node::Text(_) | Node::Comment(_) => {}
        }
    }

    names
}

fn has_unmatched_default_slot(default_slot: &[Node], available: &BTreeSet<String>) -> bool {
    !available.contains("default") && default_slot.iter().any(|node| !is_trivia(node))
}

/// Whitespace-only text and comments carry no slot content: an invocation
/// wrapped over lines around its `<template slot="...">` children has nothing
/// to place in a default `<slot>`.
fn is_trivia(node: &Node) -> bool {
    match node {
        Node::Text(chunks) => chunks
            .iter()
            .all(|chunk| matches!(chunk, TextChunk::Static(text) if text.trim().is_empty())),
        Node::Comment(_) => true,
        _ => false,
    }
}

fn slot_template(
    node: &mrk_parse_html::Node,
) -> Option<(&mrk_parse_html::Element, &mrk_parse_html::Attribute)> {
    let mrk_parse_html::Node::Element(template_el) = node else {
        return None;
    };

    if template_el.name != "template" {
        return None;
    }

    let slot_attr = template_el.attributes.iter().find(|a| a.name == "slot")?;
    Some((template_el, slot_attr))
}
