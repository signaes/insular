//! Markdown parsing and rendering for content pages.
//!
//! Content pages live under `content/` as `.md` files with optional YAML
//! frontmatter. The parser lives in the `insular` crate so that
//! `insular-core` keeps its zero third-party dependency invariant.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Value};
use mrk::{Attribute, AttributeType, Element, Node};
use pulldown_cmark::{Options, Parser};

/// A parsed markdown content page.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMarkdown {
    /// Frontmatter keys converted to insular `Value`.
    pub frontmatter: BTreeMap<String, Value>,

    /// Raw markdown body (without frontmatter).
    pub body_markdown: String,

    /// Body rendered to HTML.
    pub body_html: String,
}

/// Parse a markdown source file.
///
/// Returns an error with `file:line:col` pointing at the frontmatter if the
/// YAML cannot be parsed.
pub fn parse(source: &str, path: &Path) -> Result<ParsedMarkdown, Diagnostic> {
    let (frontmatter_source, body) = split_frontmatter(source);

    let frontmatter = match frontmatter_source {
        Some(source) => parse_frontmatter(source, path)?,
        None => BTreeMap::new(),
    };

    let body_html = markdown_to_html(body);

    Ok(ParsedMarkdown {
        frontmatter,
        body_markdown: body.to_string(),
        body_html,
    })
}

/// Render markdown to HTML with the enabled CommonMark extensions.
pub fn markdown_to_html(markdown: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// Rewrite every image/link URL in a markdown body using `rewrite_url`.
///
/// The returned string is still markdown; render it with `markdown_to_html`
/// afterwards.
pub fn rewrite_urls(markdown: &str, mut rewrite_url: impl FnMut(&str) -> String) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut out = String::with_capacity(markdown.len());
    let mut last_end = 0;

    for (event, range) in parser.into_offset_iter() {
        if let pulldown_cmark::Event::Start(tag) = event {
            if let Some((start, end, url)) = link_tag_range(&tag, range, markdown) {
                out.push_str(&markdown[last_end..start]);
                out.push_str(&rewrite_url(url));
                last_end = end;
            }
        }
    }

    out.push_str(&markdown[last_end..]);
    out
}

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
            if !out.is_empty() && !out.ends_with('\n') {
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
            let marker = if el.name.as_ref() == "ol" { "1." } else { "-" };
            let indent = "  ".repeat(list_depth);
            out.push_str(&format!("{indent}{marker} "));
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
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            if let Some(Node::Element(code)) = el
                .children
                .iter()
                .find(|n| matches!(n, Node::Element(e) if e.name.as_ref() == "code"))
            {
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
            if !out.is_empty() && !out.ends_with('\n') {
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
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&"#".repeat(level));
    out.push(' ');
    children_to_markdown(el, out, 0);
    out.push('\n');
}

fn list_to_markdown(el: &mrk::Element, out: &mut String, list_depth: usize) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    let is_ordered = el.name.as_ref() == "ol";
    for (index, child) in el.children.iter().enumerate() {
        if let mrk::Node::Element(li) = child {
            let marker = if is_ordered {
                format!("{}.", index + 1)
            } else {
                "-".to_string()
            };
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

fn children_text(el: &Element) -> String {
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

fn attr_value(attrs: &[Attribute], key: &str) -> Option<String> {
    for attr in attrs {
        if attr.key == key {
            if let AttributeType::KeyValue(_, value) = &attr.attr {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn escape_markdown_text(text: &str) -> String {
    text.replace('[', "\\[")
        .replace(']', "\\]")
        .replace('*', "\\*")
        .replace('`', "\\`")
        .replace('_', "\\_")
}

fn split_frontmatter(source: &str) -> (Option<&str>, &str) {
    if !source.starts_with("---") {
        return (None, source);
    }

    let after_open = &source[3..];
    let Some(close_pos) = find_frontmatter_close(after_open) else {
        return (None, source);
    };

    let frontmatter = &after_open[..close_pos];
    let body_start = 3 + close_pos + 3;
    let body = if body_start >= source.len() {
        ""
    } else {
        &source[body_start..]
    };

    (Some(frontmatter), body)
}

fn find_frontmatter_close(text: &str) -> Option<usize> {
    for (i, ch) in text.char_indices() {
        if ch == '-' && text[i..].starts_with("---") {
            let after = i + 3;
            if after == text.len() || text[after..].starts_with('\n') {
                return Some(i);
            }
        }
    }
    None
}

fn parse_frontmatter(source: &str, path: &Path) -> Result<BTreeMap<String, Value>, Diagnostic> {
    let trimmed = source.trim_start_matches('\n');
    let value: serde_yaml::Value = serde_yaml::from_str(trimmed)
        .map_err(|err| Diagnostic::new(path, 1, 1, format!("invalid YAML frontmatter: {err}")))?;

    let serde_yaml::Value::Mapping(mapping) = value else {
        return Err(Diagnostic::new(
            path,
            1,
            1,
            "YAML frontmatter must be an object",
        ));
    };

    let mut out = BTreeMap::new();
    for (key, val) in mapping {
        let serde_yaml::Value::String(key) = key else {
            continue;
        };
        out.insert(key, yaml_to_value(val));
    }

    Ok(out)
}

fn yaml_to_value(value: serde_yaml::Value) -> Value {
    match value {
        serde_yaml::Value::Null => Value::Null,
        serde_yaml::Value::Bool(b) => Value::Bool(b),
        serde_yaml::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else if let Some(f) = n.as_f64() {
                Value::Float(f)
            } else {
                Value::Null
            }
        }
        serde_yaml::Value::String(s) => Value::from(s),
        serde_yaml::Value::Sequence(seq) => {
            Value::List(seq.into_iter().map(yaml_to_value).collect())
        }
        serde_yaml::Value::Mapping(map) => Value::Map(
            map.into_iter()
                .filter_map(|(k, v)| match k {
                    serde_yaml::Value::String(s) => Some((s, yaml_to_value(v))),
                    _ => None,
                })
                .collect(),
        ),
        serde_yaml::Value::Tagged(tagged) => yaml_to_value(tagged.value),
    }
}

fn link_tag_range<'a>(
    tag: &'a pulldown_cmark::Tag<'a>,
    range: std::ops::Range<usize>,
    markdown: &'a str,
) -> Option<(usize, usize, &'a str)> {
    let (url, link_range) = match tag {
        pulldown_cmark::Tag::Link { dest_url, .. } => (dest_url.as_ref(), range),
        pulldown_cmark::Tag::Image { dest_url, .. } => (dest_url.as_ref(), range),
        _ => return None,
    };

    let link_text = &markdown[link_range.start..link_range.end];
    let url_start = link_text.find(url)?;
    let absolute_start = link_range.start + url_start;
    Some((absolute_start, absolute_start + url.len(), url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_frontmatter_and_body() {
        let source = "---\ntitle: Hello\n---\n\n# Hello\n";
        let parsed = parse(source, Path::new("content/hello.md")).unwrap();

        assert_eq!(
            parsed.frontmatter.get("title"),
            Some(&Value::from("Hello".to_string()))
        );
        assert_eq!(parsed.body_markdown.trim(), "# Hello");
        assert!(parsed.body_html.contains("<h1>Hello</h1>"));
    }

    #[test]
    fn no_frontmatter_parses_body_only() {
        let source = "# Hello\n";
        let parsed = parse(source, Path::new("content/hello.md")).unwrap();

        assert!(parsed.frontmatter.is_empty());
        assert_eq!(parsed.body_markdown.trim(), "# Hello");
    }

    #[test]
    fn table_extension_renders_table() {
        let source = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let html = markdown_to_html(source);
        assert!(html.contains("<table>"));
    }

    #[test]
    fn rewrite_urls_updates_links_and_images() {
        let source = "[text](old-link)\n\n![alt](old-img)\n";
        let rewritten = rewrite_urls(source, |url| format!("rewritten-{url}"));
        assert!(rewritten.contains("[text](rewritten-old-link)"));
        assert!(rewritten.contains("![alt](rewritten-old-img)"));
    }

    #[test]
    fn malformed_frontmatter_is_an_error() {
        let source = "---\ntitle: [\n---\n\nbody\n";
        let err = parse(source, Path::new("content/bad.md")).unwrap_err();
        assert!(err.message.contains("invalid YAML frontmatter"));
    }
}
