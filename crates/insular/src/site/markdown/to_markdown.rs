use super::to_markdown_text::{
    attr_value, children_text, escape_markdown_text, first_code_child, list_marker,
    needs_leading_newline,
};
use super::*;

/// Convert a rendered `mrk::Node` tree to a best-effort Markdown string.
///
/// This is intentionally simple: headings, paragraphs, links, images, lists,
/// emphasis, and inline code are preserved; everything else falls back to
/// its text content or raw HTML.
pub fn mrk_nodes_to_markdown(nodes: &[Node]) -> String {
    let mut out = String::new();

    for node in nodes {
        node_to_markdown(node, &mut out, 0);
    }
    out
}

fn node_to_markdown(node: &Node, out: &mut String, list_depth: usize) {
    match node {
        Node::Text(text) => out.push_str(&escape_markdown_text(text)),
        Node::Raw(raw) => out.push_str(raw),
        Node::Element(el) => element_to_markdown(el, out, list_depth),
    }
}

fn element_to_markdown(el: &Element, out: &mut String, list_depth: usize) {
    match el.name.as_ref() {
        "h1" => heading_to_markdown(el, out, 1),
        "h2" => heading_to_markdown(el, out, 2),
        "h3" => heading_to_markdown(el, out, 3),
        "h4" => heading_to_markdown(el, out, 4),
        "h5" => heading_to_markdown(el, out, 5),
        "h6" => heading_to_markdown(el, out, 6),
        "p" => {
            if needs_leading_newline(out) {
                out.push('\n');
            }
            children_to_markdown(el, out, list_depth);
            out.push('\n');
        }
        "a" => {
            let href = attr_value(&el.attributes, "href").unwrap_or_default();
            let text = children_text(el);
            out.push_str(&format!("[{text}]({href})"));
        }
        "img" => {
            let src = attr_value(&el.attributes, "src").unwrap_or_default();
            let alt = attr_value(&el.attributes, "alt").unwrap_or_default();
            out.push_str(&format!("![{alt}]({src})"));
        }
        "ul" | "ol" => list_to_markdown(el, out, list_depth),
        "li" => {
            let indent = "  ".repeat(list_depth);
            out.push_str(&format!("{indent}- "));
            children_to_markdown(el, out, list_depth + 1);
            out.push('\n');
        }
        "strong" | "b" => {
            out.push_str("**");
            children_to_markdown(el, out, list_depth);
            out.push_str("**");
        }
        "em" | "i" => {
            out.push('*');
            children_to_markdown(el, out, list_depth);
            out.push('*');
        }
        "code" => {
            out.push('`');
            children_to_markdown(el, out, list_depth);
            out.push('`');
        }
        "pre" => {
            if needs_leading_newline(out) {
                out.push('\n');
            }

            if let Some(code) = first_code_child(&el.children) {
                out.push_str("```\n");
                children_to_markdown(code, out, list_depth);
                out.push_str("\n```\n");
            } else {
                out.push_str("```\n");
                children_to_markdown(el, out, list_depth);
                out.push_str("\n```\n");
            }
        }
        "br" => out.push('\n'),
        "blockquote" => {
            if needs_leading_newline(out) {
                out.push('\n');
            }
            let content = children_markdown(el, list_depth);

            for line in content.trim().lines() {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
        }
        "div" | "span" | "section" | "article" | "main" | "header" | "footer" | "nav" | "aside" => {
            children_to_markdown(el, out, list_depth)
        }
        _ => children_to_markdown(el, out, list_depth),
    }
}

fn heading_to_markdown(el: &mrk::Element, out: &mut String, level: usize) {
    if needs_leading_newline(out) {
        out.push('\n');
    }
    out.push_str(&"#".repeat(level));
    out.push(' ');
    children_to_markdown(el, out, 0);
    out.push('\n');
}

fn list_to_markdown(el: &mrk::Element, out: &mut String, list_depth: usize) {
    if needs_leading_newline(out) {
        out.push('\n');
    }
    let is_ordered = el.name.as_ref() == "ol";

    for (index, child) in el.children.iter().enumerate() {
        if let mrk::Node::Element(li) = child {
            let marker = list_marker(is_ordered, index);
            let indent = "  ".repeat(list_depth);
            out.push_str(&format!("{indent}{marker} "));
            children_to_markdown(li, out, list_depth + 1);
            out.push('\n');
        } else {
            node_to_markdown(child, out, list_depth);
        }
    }
}

fn children_to_markdown(el: &Element, out: &mut String, list_depth: usize) {
    for child in &el.children {
        node_to_markdown(child, out, list_depth);
    }
}

fn children_markdown(el: &Element, list_depth: usize) -> String {
    let mut out = String::new();
    children_to_markdown(el, &mut out, list_depth);
    out
}
