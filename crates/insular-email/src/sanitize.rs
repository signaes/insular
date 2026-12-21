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
                .retain(|attr| !attr.key.as_str().starts_with("data-insular-"));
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
            Node::Element(el) if is_script_or_style(el) => {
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

fn is_script_or_style(el: &mrk::Element) -> bool {
    el.name == "script" || el.name == "style"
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use mrk::{attr, el};

    fn element(name: &'static str, children: Vec<Node>) -> Node {
        Node::Element(el(name).set_children(children))
    }

    #[test]
    fn sanitize_strips_runtime_attributes_and_recurses() {
        let nested = el("span")
            .push_attr(attr("data-insular-id"))
            .set_children(vec![Node::Text("nested".into())]);
        let div = el("div")
            .append_attrs(vec![
                attr("data-insular-component").value("card"),
                attr("class").value("keep"),
            ])
            .set_children(vec![Node::Element(nested)]);
        let mut nodes = vec![
            Node::Element(div),
            Node::Raw("<!-- comment -->".into()),
            Node::Text("plain".into()),
        ];

        sanitize_email_nodes(&mut nodes);

        let expected_nested = el("span").set_children(vec![Node::Text("nested".into())]);
        let expected_div = el("div")
            .push_attr(attr("class").value("keep"))
            .set_children(vec![Node::Element(expected_nested)]);
        assert_eq!(
            nodes,
            vec![
                Node::Element(expected_div),
                Node::Raw("<!-- comment -->".into()),
                Node::Text("plain".into()),
            ]
        );
    }

    #[test]
    fn strip_removes_script_and_style_at_all_depths() {
        let div = el("div").set_children(vec![
            Node::Text("keep".into()),
            element("style", vec![Node::Text("p{}".into())]),
            Node::Raw("<!-- raw -->".into()),
        ]);
        let nodes = vec![
            element("script", vec![Node::Text("alert(1)".into())]),
            Node::Element(div),
            Node::Text("top".into()),
            Node::Raw("<!DOCTYPE html>".into()),
        ];

        let stripped = strip_scripts_and_styles(nodes);

        let expected_div = el("div").set_children(vec![
            Node::Text("keep".into()),
            Node::Raw("<!-- raw -->".into()),
        ]);
        assert_eq!(
            stripped,
            vec![
                Node::Element(expected_div),
                Node::Text("top".into()),
                Node::Raw("<!DOCTYPE html>".into()),
            ]
        );
    }

    #[test]
    fn full_document_detection_cases() {
        let cases: Vec<(Vec<Node>, bool)> = vec![
            (vec![Node::Raw("<!DOCTYPE html>".into())], true),
            (vec![Node::Raw("  <!doctype html>".into())], false),
            (vec![element("html", vec![])], true),
            (vec![Node::Text("hello".into())], false),
            (vec![Node::Raw("<div>".into())], false),
            (vec![element("div", vec![])], false),
        ];

        for (nodes, expected) in cases {
            assert_eq!(is_full_document(&nodes), expected, "nodes {nodes:?}");
        }
    }

    #[test]
    fn extract_title_finds_first_title_and_concatenates_text() {
        let title = element(
            "title",
            vec![
                Node::Text("Hello ".into()),
                element("b", vec![Node::Text("big".into())]),
                Node::Raw(" world".into()),
            ],
        );
        let nodes = vec![
            Node::Text("ignored".into()),
            Node::Raw("<meta>".into()),
            element(
                "head",
                vec![title, element("title", vec![Node::Text("second".into())])],
            ),
        ];

        assert_eq!(extract_title(&nodes), Some("Hello big world".to_string()));
        assert_eq!(extract_title(&[Node::Text("none".into())]), None);
    }
}
