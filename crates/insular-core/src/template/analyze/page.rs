//! Page-mode analysis: extracts top-level named slot fillers for layouts.

use std::collections::BTreeMap;
use std::path::Path;

use crate::Diagnostic;
use crate::error::TemplateError;
use crate::template::ast::{AnalyzedSlots, ComponentCall, Node};
use crate::template::render;

use super::Aliases;
use super::analyzer::Analyzer;
use super::import::{ImportStack, is_import_element, register_import};
use super::literal::has_literal_content;

/// Analyzed page template, separating the page body from top-level named
/// slot fillers intended for a layout.
#[derive(Debug, Clone)]
pub struct PageAnalysis {
    /// The page body template, with top-level `<template slot="...">` fillers
    /// removed.
    pub template: crate::Template,

    /// Named slot content extracted from top-level `<template slot="name">`
    /// elements, keyed by slot name.
    pub named_slots: BTreeMap<String, Vec<Node>>,
}

impl PageAnalysis {
    /// Render a named slot filler to `mrk` nodes using the page's props.
    pub fn named_slot_nodes(&self, name: &str, props: &crate::Props) -> Vec<mrk::Node> {
        self.named_slot_nodes_with_context(name, props, &render::Context::default())
    }

    /// Render a named slot filler with an explicit function registry.
    pub fn named_slot_nodes_with_context(
        &self,
        name: &str,
        props: &crate::Props,
        ctx: &render::Context,
    ) -> Vec<mrk::Node> {
        self.named_slots
            .get(name)
            .map(|nodes| {
                render::render_nodes_with_context(nodes, props, &AnalyzedSlots::default(), ctx)
            })
            .unwrap_or_default()
    }
}

/// Analyze a page source string.
///
/// Pages may contain top-level `<template slot="name">` elements that fill a
/// layout's named slots. These are extracted into [`PageAnalysis::named_slots`]
/// and are not part of the page body.
pub fn analyze_page(source: &str, origin: &Path) -> Result<PageAnalysis, TemplateError> {
    analyze_page_with_aliases(source, origin, &Aliases::new())
}

/// Analyze a page source string with global aliases.
pub fn analyze_page_with_aliases(
    source: &str,
    origin: &Path,
    aliases: &Aliases,
) -> Result<PageAnalysis, TemplateError> {
    analyze_page_with_stack(source, origin, &mut ImportStack::new(), aliases)
}

fn analyze_page_with_stack(
    source: &str,
    origin: &Path,
    stack: &mut ImportStack,
    aliases: &Aliases,
) -> Result<PageAnalysis, TemplateError> {
    let source_map = mrk_parse_html::SourceMap::new(source);
    let document = mrk_parse_html::parse_document(source).map_err(|err| {
        let span = err.span();
        let position = source_map.line_column(span.start());
        let (line, column) = (position.line, position.column);
        TemplateError::new(Diagnostic::new(origin, line, column, err.to_string()))
    })?;

    let mut analyzer = Analyzer::new(source, origin, stack, aliases);

    let mut imports = Vec::new();
    let mut content = Vec::new();

    for node in &document.nodes {
        if let mrk_parse_html::Node::Element(el) = node
            && is_import_element(el)
        {
            imports.push(el.clone());
            continue;
        }

        content.push(node.clone());
    }

    for el in &imports {
        register_import(&mut analyzer, el)?;
    }

    let mut named_slots: BTreeMap<String, Vec<Node>> = BTreeMap::new();
    let mut body_content: Vec<mrk_parse_html::Node> = Vec::new();

    for node in content {
        if let Some((el, slot_attr)) = top_level_slot_template(&node) {
            let name = slot_attr.value.as_deref().unwrap_or_default().to_string();
            let children = analyzer.analyze_children(&el.children)?;
            named_slots.insert(name, children);
            continue;
        }

        body_content.push(node);
    }

    analyzer.roots = analyzer.analyze_children(&body_content)?;
    analyzer.named_slots = named_slots.clone();

    if analysis_contains_slot(&analyzer.roots, &named_slots) {
        analyzer.diagnostics.push(Diagnostic::new(
            origin,
            1,
            1,
            "pages cannot contain `<slot>`",
        ));
    }

    if analyzer.diagnostics.is_empty() {
        Ok(PageAnalysis {
            template: crate::Template::from(analyzer.finish()),
            named_slots,
        })
    } else {
        Err(TemplateError {
            diagnostics: analyzer.diagnostics,
        })
    }
}

fn page_contains_slot(nodes: &[Node]) -> bool {
    for node in nodes {
        match node {
            Node::Element(el) if el.name == "slot" => return true,
            Node::Element(el) if !has_literal_content(&el.name) => {
                if page_contains_slot(&el.children) {
                    return true;
                }
            }
            Node::Element(_) => {}
            Node::Component(call)
                // Slot definitions inside a component definition are allowed;
                // do not recurse into the component body. Slot content passed
                // to a component is in the page scope, so check it.
                if component_call_contains_slot(call) => {
                    return true;
                }
            _ => {}
        }
    }

    false
}

fn top_level_slot_template(
    node: &mrk_parse_html::Node,
) -> Option<(&mrk_parse_html::Element, &mrk_parse_html::Attribute)> {
    let mrk_parse_html::Node::Element(el) = node else {
        return None;
    };

    if el.name != "template" {
        return None;
    }

    let slot_attr = el.attributes.iter().find(|a| a.name == "slot")?;
    Some((el, slot_attr))
}

fn analysis_contains_slot(roots: &[Node], named_slots: &BTreeMap<String, Vec<Node>>) -> bool {
    page_contains_slot(roots) || named_slots.values().any(|nodes| page_contains_slot(nodes))
}

fn component_call_contains_slot(call: &ComponentCall) -> bool {
    page_contains_slot(&call.default_slot)
        || call
            .named_slots
            .values()
            .any(|nodes| page_contains_slot(nodes))
}
