//! Build-time generation of JavaScript island views from analyzed insular
//! component templates.
//!
//! M8.2 supports only the static shell: a single root element with literal
//! tags, static attributes, static text, and no directives, interpolation,
//! child components, slots, fragments, or multiple roots. Later milestones
//! expand this to the full directive set and hydration boundaries.

#![allow(dead_code)]

use std::fmt::Write;

use insular_core::template::ast::{
    AttrChunk, Attribute, ComponentCall, Element, Node, Template, TextChunk,
};

/// Error produced while generating a JavaScript view.
#[derive(Debug, Clone, PartialEq)]
pub enum JsCodegenError {
    /// The template has no root node.
    EmptyTemplate,

    /// The template has more than one root node.
    MultipleRoots,

    /// The root or a child node is a kind that M8.2 does not yet generate.
    UnsupportedNode {
        /// Human-readable description of what is unsupported.
        what: &'static str,
    },
}

impl std::fmt::Display for JsCodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "cannot generate a view for an empty template"),
            Self::MultipleRoots => {
                write!(f, "static-shell codegen requires a single root element")
            }
            Self::UnsupportedNode { what } => {
                write!(f, "unsupported for static-shell codegen: {what}")
            }
        }
    }
}

impl std::error::Error for JsCodegenError {}

/// Generate a JavaScript view module for a single-island component template.
///
/// The returned string is an ESM module that default-exports a
/// `view(model, send)` function returning a virtual DOM tree compatible with
/// the `@insular/runtime` package.
pub fn generate_view(template: &Template) -> Result<String, JsCodegenError> {
    let significant_roots: Vec<&Node> = template
        .roots
        .iter()
        .filter(|node| !is_whitespace_only(node))
        .collect();

    let root = match significant_roots.as_slice() {
        [] => return Err(JsCodegenError::EmptyTemplate),
        [single] => *single,
        [..] => return Err(JsCodegenError::MultipleRoots),
    };

    let mut out = String::new();

    writeln!(&mut out, "import {{ h, text }} from \"@insular/runtime\";").unwrap();
    writeln!(&mut out).unwrap();
    writeln!(&mut out, "export default function view(model, send) {{").unwrap();
    write!(&mut out, "  return ").unwrap();
    write_node(&mut out, root, 1)?;
    writeln!(&mut out, ";").unwrap();
    writeln!(&mut out, "}}").unwrap();

    Ok(out)
}

fn write_node(out: &mut String, node: &Node, indent: usize) -> Result<(), JsCodegenError> {
    match node {
        Node::Element(el) => write_element(out, el, indent),
        Node::Text(chunks) => write_text(out, chunks),
        Node::Comment(_) => Err(JsCodegenError::UnsupportedNode { what: "comment" }),
        Node::Doctype(_) => Err(JsCodegenError::UnsupportedNode { what: "doctype" }),
        Node::Component(ComponentCall {
            island: Some(_), ..
        }) => Err(JsCodegenError::UnsupportedNode {
            what: "island component invocation",
        }),
        Node::Component(ComponentCall { island: None, .. }) => {
            Err(JsCodegenError::UnsupportedNode {
                what: "component invocation",
            })
        }
        Node::Raw(_) => Err(JsCodegenError::UnsupportedNode {
            what: "raw mrk node",
        }),
    }
}

fn write_element(out: &mut String, el: &Element, indent: usize) -> Result<(), JsCodegenError> {
    if !el.directives.is_empty() {
        return Err(JsCodegenError::UnsupportedNode { what: "directive" });
    }

    write!(out, "h({}, ", js_string_literal(&el.name)).unwrap();
    write_props(out, &el.attributes)?;
    write!(out, ", ").unwrap();
    write_children(out, &el.children, indent)?;
    write!(out, ")").unwrap();

    Ok(())
}

fn write_props(out: &mut String, attributes: &[Attribute]) -> Result<(), JsCodegenError> {
    if attributes.is_empty() {
        write!(out, "{{}}").unwrap();
        return Ok(());
    }

    write!(out, "{{ ").unwrap();

    for (i, attr) in attributes.iter().enumerate() {
        if i > 0 {
            write!(out, ", ").unwrap();
        }

        write!(out, "{}: ", js_key(&attr.name)).unwrap();

        match attr.value.as_slice() {
            [] => {
                // Bare attribute: `disabled` -> true.
                write!(out, "true").unwrap();
            }
            [AttrChunk::Static(value)] if value.is_empty() => {
                // Empty static value (`disabled=""`) renders as a bare
                // attribute, matching the server-side interpreter.
                write!(out, "true").unwrap();
            }
            [AttrChunk::Static(value)] => {
                write!(out, "{}", js_string_literal(value)).unwrap();
            }
            _ => {
                return Err(JsCodegenError::UnsupportedNode {
                    what: "dynamic attribute value",
                });
            }
        }
    }

    write!(out, " }}").unwrap();

    Ok(())
}

fn write_children(
    out: &mut String,
    children: &[Node],
    indent: usize,
) -> Result<(), JsCodegenError> {
    let non_empty: Vec<&Node> = children
        .iter()
        .filter(|child| !is_whitespace_only(child))
        .collect();

    if non_empty.is_empty() {
        write!(out, "[]").unwrap();
        return Ok(());
    }

    if non_empty.len() == 1 {
        write_node(out, non_empty[0], indent + 1)?;
        return Ok(());
    }

    writeln!(out, "[").unwrap();

    for (i, child) in non_empty.iter().enumerate() {
        write_indent(out, indent + 1);
        write_node(out, child, indent + 1)?;
        if i + 1 < non_empty.len() {
            write!(out, ",").unwrap();
        }
        writeln!(out).unwrap();
    }

    write_indent(out, indent);
    write!(out, "]").unwrap();

    Ok(())
}

fn write_text(out: &mut String, chunks: &[TextChunk]) -> Result<(), JsCodegenError> {
    match chunks {
        [TextChunk::Static(value)] => {
            write!(out, "{}", js_string_literal(value)).unwrap();
            Ok(())
        }
        [] => {
            write!(out, "\"\"").unwrap();
            Ok(())
        }
        _ => Err(JsCodegenError::UnsupportedNode {
            what: "text interpolation",
        }),
    }
}

fn is_whitespace_only(node: &Node) -> bool {
    match node {
        Node::Text(chunks) => chunks.iter().all(|chunk| match chunk {
            TextChunk::Static(s) => s.trim().is_empty(),
            TextChunk::Expr(_) => false,
        }),
        _ => false,
    }
}

fn write_indent(out: &mut String, indent: usize) {
    for _ in 0..indent {
        out.push_str("  ");
    }
}

fn js_key(name: &str) -> String {
    // Identifiers that are valid JavaScript property names can be emitted
    // bare; everything else is quoted. We conservatively quote any name that
    // contains a character outside [A-Za-z0-9_$] or starts with a digit.
    if is_js_identifier(name) {
        name.to_string()
    } else {
        js_string_literal(name)
    }
}

fn is_js_identifier(name: &str) -> bool {
    let mut chars = name.chars();

    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }

    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn js_string_literal(value: &str) -> String {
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
                write!(&mut out, "\\u{:04x}", c as u32).unwrap();
            }
            c => out.push(c),
        }
    }

    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use insular_core::template::analyze::analyze;
    use std::path::Path;

    fn analyze_component(source: &str) -> Template {
        analyze(source, Path::new("components/test.html")).expect("analyze should succeed")
    }

    #[test]
    fn single_static_element() {
        let template = analyze_component("<p>hello</p>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("import { h, text } from \"@insular/runtime\";"));
        assert!(js.contains("export default function view(model, send) {"));
        assert!(js.contains("return h(\"p\", {}, \"hello\")"));
    }

    #[test]
    fn element_with_static_attributes() {
        let template = analyze_component("<a href=\"/about\" class=\"link\" disabled>About</a>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("href: \"/about\""));
        assert!(js.contains("class: \"link\""));
        assert!(js.contains("disabled: true"));
    }

    #[test]
    fn nested_elements() {
        let template = analyze_component("<article><h1>Title</h1><p>Body</p></article>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("h(\"article\", {}, ["));
        assert!(js.contains("h(\"h1\", {}, \"Title\")"));
        assert!(js.contains("h(\"p\", {}, \"Body\")"));
    }

    #[test]
    fn empty_template_errors() {
        let template = analyze_component("");
        let err = generate_view(&template).unwrap_err();

        assert_eq!(err, JsCodegenError::EmptyTemplate);
    }

    #[test]
    fn multiple_roots_errors() {
        let template = analyze_component("<p>one</p><p>two</p>");
        let err = generate_view(&template).unwrap_err();

        assert_eq!(err, JsCodegenError::MultipleRoots);
    }

    #[test]
    fn directive_errors() {
        let template = analyze_component("<p :if=\"show\">hello</p>");
        let err = generate_view(&template).unwrap_err();

        assert_eq!(err, JsCodegenError::UnsupportedNode { what: "directive" });
    }

    #[test]
    fn interpolation_errors() {
        let template = analyze_component("<p>{{ name }}</p>");
        let err = generate_view(&template).unwrap_err();

        assert_eq!(
            err,
            JsCodegenError::UnsupportedNode {
                what: "text interpolation",
            }
        );
    }

    #[test]
    fn component_invocation_errors() {
        let dir = std::env::temp_dir().join("insular_codegen_component_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let icon_path = dir.join("icon.html");
        std::fs::write(&icon_path, "<span></span>").unwrap();

        let test_path = dir.join("test.html");
        std::fs::write(
            &test_path,
            "<link rel=\"insular-import\" href=\"./icon.html\"><p><icon></icon></p>",
        )
        .unwrap();

        let template = insular_core::template::analyze::analyze(
            &std::fs::read_to_string(&test_path).unwrap(),
            &test_path,
        )
        .unwrap();

        let err = generate_view(&template).unwrap_err();

        assert_eq!(
            err,
            JsCodegenError::UnsupportedNode {
                what: "component invocation",
            }
        );
    }

    #[test]
    fn js_string_literal_escapes_quotes() {
        assert_eq!(js_string_literal("a\"b"), "\"a\\\"b\"");
    }

    #[test]
    fn generated_static_shell_fixture_matches_checked_in_view() {
        let html_path = Path::new("../../js/runtime/tests/fixtures/static-shell.html");
        let view_path = Path::new("../../js/runtime/tests/fixtures/static-shell-view.js");

        let source = std::fs::read_to_string(html_path).expect("read fixture html");
        let expected = std::fs::read_to_string(view_path).expect("read fixture view");

        let template = analyze(&source, html_path).expect("analyze fixture html");
        let generated = generate_view(&template).expect("generate view");

        assert_eq!(generated, expected);
    }
}
