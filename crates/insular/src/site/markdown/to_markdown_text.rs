//! Text extraction, escaping, and attribute helpers for Markdown rendering.

use super::*;

pub(super) fn children_text(el: &Element) -> String {
    let mut out = String::new();
    collect_text(&Node::Element(el.clone()), &mut out);
    out
}

fn collect_text(node: &Node, out: &mut String) {
    match node {
        Node::Text(text) => out.push_str(text),
        Node::Raw(raw) => out.push_str(raw),
        Node::Element(el) => {
            for child in &el.children {
                collect_text(child, out);
            }
        }
    }
}

pub(super) fn attr_value(attrs: &[Attribute], key: &str) -> Option<String> {
    for attr in attrs {
        if let Some(value) = attribute_value(attr, key) {
            return Some(value.to_string());
        }
    }
    None
}

fn attribute_value<'a>(attr: &'a Attribute, key: &str) -> Option<&'a str> {
    if attr.key.as_str() != key {
        return None;
    }

    let AttributeType::KeyValue(value) = &attr.attr else {
        return None;
    };

    Some(value.as_ref())
}

pub(super) fn first_code_child(children: &[Node]) -> Option<&Element> {
    children.iter().find_map(|node| match node {
        Node::Element(el) if el.name.as_ref() == "code" => Some(el),
        _ => None,
    })
}

pub(super) fn needs_leading_newline(out: &str) -> bool {
    !out.is_empty() && !out.ends_with('\n')
}

pub(super) fn escape_markdown_text(text: &str) -> String {
    text.replace('[', "\\[")
        .replace(']', "\\]")
        .replace('*', "\\*")
        .replace('`', "\\`")
        .replace('_', "\\_")
}

pub(super) fn list_marker(is_ordered: bool, index: usize) -> String {
    if is_ordered {
        format!("{}.", index + 1)
    } else {
        "-".to_string()
    }
}
