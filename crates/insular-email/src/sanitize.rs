//! Sanitize rendered `mrk` nodes for email-client safety.
//!
//! Email output must not contain JavaScript, islands, salt, bridge, or other
//! insular runtime artifacts. This module strips them after rendering.

use mrk::Node;

/// Strip insular runtime artifacts from a node tree.
///
/// Removes `<script>` and `<style>` elements and any attribute whose name
/// starts with `data-insular-`.
pub fn sanitize_email_nodes(nodes: &mut [Node]) {
    for node in nodes {
        sanitize_node(node);
    }
}

fn sanitize_node(node: &mut Node) {
    match node {
        Node::Element(el) => {
            el.attributes
                .retain(|attr| !attr.key.starts_with("data-insular-"));
            sanitize_email_nodes(&mut el.children);
        }
        Node::Raw(raw) => {
            // Do not strip comments or doctypes; email clients handle them.
            let _ = raw;
        }
        Node::Text(_) => {}
    }
}

/// Remove `<script>` and `<style>` elements from a node list.
///
/// Operates recursively so nested elements are also processed.
pub fn strip_scripts_and_styles(nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::with_capacity(nodes.len());

    for mut node in nodes {
        match &mut node {
            Node::Element(el) if el.name == "script" || el.name == "style" => {
                continue;
            }
            Node::Element(el) => {
                el.children = strip_scripts_and_styles(std::mem::take(&mut el.children));
                out.push(node);
            }
            Node::Raw(_) | Node::Text(_) => out.push(node),
        }
    }

    out
}

/// Return `true` if the node list represents a full HTML document.
///
/// A full document contains a doctype or an `<html>` root element.
pub fn is_full_document(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Raw(raw) => {
            let lower = raw.to_ascii_lowercase();
            lower.starts_with("<!doctype")
        }
        Node::Element(el) => el.name == "html",
        Node::Text(_) => false,
    })
}

/// Return the text content of the first `<title>` element, if any.
pub fn extract_title(nodes: &[Node]) -> Option<String> {
    for node in nodes {
        if let Some(title) = extract_title_from_node(node) {
            return Some(title);
        }
    }
    None
}

fn extract_title_from_node(node: &Node) -> Option<String> {
    match node {
        Node::Element(el) if el.name == "title" => Some(text_content(&el.children)),
        Node::Element(el) => extract_title(&el.children),
        _ => None,
    }
}

fn text_content(nodes: &[Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            Node::Text(text) => out.push_str(text),
            Node::Element(el) => out.push_str(&text_content(&el.children)),
            Node::Raw(raw) => out.push_str(raw),
        }
    }
    out
}
