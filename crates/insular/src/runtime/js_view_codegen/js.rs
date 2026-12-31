use super::*;

pub(super) fn as_if_element(node: &Node) -> Option<&Element> {
    match node {
        Node::Element(el) if is_if_element(el) => Some(el),
        _ => None,
    }
}

fn is_if_element(el: &Element) -> bool {
    el.has_directive("if") && !el.has_directive("each")
}

pub(super) fn as_else_element(node: &Node) -> Option<&Element> {
    match node {
        Node::Element(el) if is_else_element(el) => Some(el),
        _ => None,
    }
}

fn is_else_element(el: &Element) -> bool {
    has_else_directive(el) && !el.has_directive("each")
}

fn has_else_directive(el: &Element) -> bool {
    el.has_directive("else-if") || el.has_directive("else")
}

pub(super) fn is_whitespace_only(node: &Node) -> bool {
    match node {
        Node::Text(chunks) => chunks.iter().all(|chunk| match chunk {
            TextChunk::Static(s) => s.trim().is_empty(),
            TextChunk::Expr(_) => false,
        }),
        _ => false,
    }
}

pub(super) fn write_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push_str("  ");
    }
}

pub(super) fn js_key(name: &str) -> String {
    if name == "__proto__" {
        format!("[{}]", js_string_literal(name))
    } else if is_js_identifier(name) {
        name.to_string()
    } else {
        js_string_literal(name)
    }
}

fn is_js_identifier(name: &str) -> bool {
    let mut chars = name.chars();

    match chars.next() {
        Some(c) if is_js_identifier_start(c) => {}
        _ => return false,
    }

    chars.all(is_js_identifier_continue)
}

fn is_js_identifier_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$'
}

fn is_js_identifier_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

pub(super) fn js_string_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');

    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            c if c.is_control() => {
                let _ = write!(&mut out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }

    out.push('"');
    out
}
