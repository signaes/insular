//! Literal-content elements whose text is never interpreted as a template.

use crate::template::ast::{AttrChunk, Attribute, Element, Node, TextChunk};

const LITERAL_CONTENT_ELEMENTS: &[&str] = &["code", "pre"];

/// Return `true` for elements whose descendants are rendered verbatim.
pub(super) fn has_literal_content(name: &str) -> bool {
    LITERAL_CONTENT_ELEMENTS.contains(&name)
}

/// Convert parsed nodes into literal template nodes without interpolation,
/// directives, or component expansion.
pub(super) fn literal_nodes(nodes: &[mrk_parse_html::Node]) -> Vec<Node> {
    nodes.iter().map(literal_node).collect()
}

fn literal_node(node: &mrk_parse_html::Node) -> Node {
    match node {
        mrk_parse_html::Node::Doctype(dt) => Node::Doctype(dt.value.clone()),
        mrk_parse_html::Node::Comment(comment) => Node::Comment(comment.value.clone()),
        mrk_parse_html::Node::Text(text) => Node::Text(vec![TextChunk::Static(text.value.clone())]),
        mrk_parse_html::Node::Element(el) => Node::Element(Element {
            name: el.name.clone(),
            local_name: el.local_name.clone(),
            directives: Vec::new(),
            salt: Vec::new(),
            attributes: el.attributes.iter().map(literal_attribute).collect(),
            children: literal_nodes(&el.children),
        }),
    }
}

fn literal_attribute(attr: &mrk_parse_html::Attribute) -> Attribute {
    let value = attr.value.as_deref().unwrap_or_default().to_string();
    Attribute {
        name: attr.name.clone(),
        value: vec![AttrChunk::Static(value)],
    }
}
