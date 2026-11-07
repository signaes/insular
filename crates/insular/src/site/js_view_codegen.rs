//! Build-time generation of JavaScript island views from analyzed insular
//! component templates.
//!
//! M8.3 supports a single root element with literal tags, static and
//! interpolated attributes/text, and the directives `:if`, `:else-if`,
//! `:else`, `:each`, and `:html`. Child components, slots, `<template>`
//! fragments, and multiple roots remain unsupported and produce clear errors.

use std::collections::BTreeMap;
use std::fmt::Write;

use insular_core::Value;
use insular_core::expr::{Expr, PathSegment};
use insular_core::template::ast::{
    AttrChunk, Attribute, ComponentCall, Directive, Element, Node, SaltArg, SaltBinding, Template,
    TextChunk,
};

/// Error produced while generating a JavaScript view.
#[derive(Debug, Clone, PartialEq)]
pub enum JsCodegenError {
    /// The template has no root node.
    EmptyTemplate,

    /// The template has more than one significant root node.
    MultipleRoots,

    /// The root or a child node is a kind that this milestone does not yet
    /// generate.
    UnsupportedNode {
        /// Human-readable description of what is unsupported.
        what: &'static str,
    },
}

impl std::fmt::Display for JsCodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "cannot generate a view for an empty template"),
            Self::MultipleRoots => write!(f, "codegen requires a single root element"),
            Self::UnsupportedNode { what } => {
                write!(f, "unsupported for JS view codegen: {what}")
            }
        }
    }
}

impl std::error::Error for JsCodegenError {}

/// Local variable scope used when generating expressions inside `:each` loops.
#[derive(Debug, Clone, Default)]
struct Scope {
    /// Maps a local name to the JS expression that holds its value.
    locals: BTreeMap<String, String>,
}

impl Scope {
    /// Return the JS expression for the base object of a path root, or `None`
    /// when the root refers to `model`.
    fn base(&self, name: &str) -> Option<&str> {
        self.locals.get(name).map(String::as_str)
    }

    /// Add a local binding.
    fn with(&self, name: &str, expression: &str) -> Self {
        let mut next = self.clone();
        next.locals.insert(name.to_string(), expression.to_string());
        next
    }
}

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

    let mut imports = vec![
        "h",
        "text",
        "raw",
        "attrValue",
        "concat",
        "get",
        "truthy",
        "toList",
        "coalesce",
        "equal",
        "less",
        "lessEqual",
        "greater",
        "greaterEqual",
        "or",
        "and",
        "not",
    ];
    imports.sort_by_key(|a| a.to_ascii_lowercase());
    writeln!(&mut out, "import {{").unwrap();
    for name in imports {
        writeln!(&mut out, "  {name},").unwrap();
    }
    writeln!(&mut out, "}} from \"@insular/runtime\";").unwrap();
    writeln!(&mut out).unwrap();
    writeln!(&mut out, "export default function view(model, send) {{").unwrap();
    write!(&mut out, "  return ").unwrap();
    write_node(&mut out, root, &Scope::default(), 1)?;
    writeln!(&mut out, ";").unwrap();
    writeln!(&mut out, "}}").unwrap();

    Ok(out)
}

fn write_node(
    out: &mut String,
    node: &Node,
    scope: &Scope,
    indent: usize,
) -> Result<(), JsCodegenError> {
    match node {
        Node::Element(el) => write_element(out, el, scope, indent),
        Node::Text(chunks) => write_text(out, chunks, scope),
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

fn write_element(
    out: &mut String,
    el: &Element,
    scope: &Scope,
    indent: usize,
) -> Result<(), JsCodegenError> {
    if el.name == "template" {
        return Err(JsCodegenError::UnsupportedNode {
            what: "template fragment",
        });
    }

    let each = el.directives.iter().find_map(|d| match d {
        Directive::Each {
            binding,
            index,
            expr,
        } => Some((binding.clone(), index.clone(), expr.clone())),
        _ => None,
    });

    let if_expr = el.directives.iter().find_map(|d| match d {
        Directive::If(expr) => Some(expr.clone()),
        _ => None,
    });

    let html_expr = el.directives.iter().find_map(|d| match d {
        Directive::Html(expr) => Some(expr.clone()),
        _ => None,
    });

    let body_scope = if let Some((binding, index, _)) = &each {
        let mut s = scope.with(binding, binding);
        if let Some(idx) = index {
            s = s.with(idx, idx);
        }
        s
    } else {
        scope.clone()
    };

    let mut body = if let Some(expr) = html_expr {
        let mut inner = String::new();
        write!(&mut inner, "h({}, ", js_string_literal(&el.name)).unwrap();
        write_props(&mut inner, &el.attributes, &el.salt, &body_scope)?;
        write!(&mut inner, ", raw({})", expr_to_js(&expr, &body_scope)).unwrap();
        write!(&mut inner, ")").unwrap();
        inner
    } else {
        let mut inner = String::new();
        write!(&mut inner, "h({}, ", js_string_literal(&el.name)).unwrap();
        write_props(&mut inner, &el.attributes, &el.salt, &body_scope)?;
        write!(&mut inner, ", ").unwrap();
        write_children(&mut inner, &el.children, &body_scope, indent + 1)?;
        write!(&mut inner, ")").unwrap();
        inner
    };

    if let Some((binding, index, expr)) = each {
        let index_name = index.as_deref().unwrap_or("_i");
        body = if let Some(if_expr) = if_expr {
            format!(
                "toList({}).map(({}, {}) => truthy({}) ? {} : null)",
                expr_to_js(&expr, scope),
                binding,
                index_name,
                expr_to_js(&if_expr, &body_scope),
                body
            )
        } else {
            format!(
                "toList({}).map(({}, {}) => {})",
                expr_to_js(&expr, scope),
                binding,
                index_name,
                body
            )
        };
    } else if let Some(expr) = if_expr {
        body = format!("truthy({}) ? {} : null", expr_to_js(&expr, scope), body);
    }

    write!(out, "{body}").unwrap();

    Ok(())
}

fn write_props(
    out: &mut String,
    attributes: &[Attribute],
    salt: &[SaltBinding],
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    if attributes.is_empty() && salt.is_empty() {
        write!(out, "{{}}").unwrap();
        return Ok(());
    }

    write!(out, "{{ ").unwrap();

    for (i, attr) in attributes.iter().enumerate() {
        if i > 0 {
            write!(out, ", ").unwrap();
        }

        write!(out, "{}: ", js_key(&attr.name)).unwrap();
        write_attr_value(out, &attr.value, scope)?;
    }

    for binding in salt {
        if !attributes.is_empty() {
            write!(out, ", ").unwrap();
        }

        write!(
            out,
            "\"data-insular-salt-{event}\": {value}",
            event = binding.event,
            value = js_string_literal(&salt_binding_value(binding))
        )
        .unwrap();
    }

    write!(out, " }}").unwrap();

    Ok(())
}

fn salt_binding_value(binding: &SaltBinding) -> String {
    let m = Value::List(
        binding
            .modifiers
            .iter()
            .map(|s| Value::from(s.clone()))
            .collect(),
    );

    let f = Value::List(
        binding
            .filters
            .iter()
            .map(|s| Value::from(s.clone()))
            .collect(),
    );

    let mut a_items = Vec::new();
    if let Some(action) = &binding.action {
        a_items.push(Value::from(action.name.clone()));
        for arg in &action.args {
            a_items.push(salt_arg_value(arg));
        }
    }
    let a = Value::List(a_items);

    let mut map = BTreeMap::new();
    map.insert("m".to_string(), m);
    map.insert("f".to_string(), f);
    map.insert("a".to_string(), a);

    insular_core::json::encode(&Value::Map(map))
}

fn salt_arg_value(arg: &SaltArg) -> Value {
    match arg {
        SaltArg::String(s) => Value::from(s.clone()),
        SaltArg::Strings(list) => {
            Value::List(list.iter().map(|s| Value::from(s.clone())).collect())
        }
        SaltArg::Object(s) => Value::from(s.clone()),
        SaltArg::Scope { kind, selector } => {
            let kind_str = match kind {
                insular_core::template::ast::ScopeKind::Parent => "parent",
                insular_core::template::ast::ScopeKind::Closest => "closest",
                insular_core::template::ast::ScopeKind::Children => "children",
                insular_core::template::ast::ScopeKind::Siblings => "siblings",
            };
            let mut scope = BTreeMap::new();
            scope.insert("kind".to_string(), Value::from(kind_str));
            if let Some(selector) = selector {
                scope.insert("selector".to_string(), Value::from(selector.clone()));
            }
            let mut obj = BTreeMap::new();
            obj.insert("_salt_scope".to_string(), Value::Map(scope));
            Value::Map(obj)
        }
    }
}

fn write_attr_value(
    out: &mut String,
    chunks: &[AttrChunk],
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    match chunks {
        [] => {
            write!(out, "true").unwrap();
        }
        [AttrChunk::Static(value)] if value.is_empty() => {
            write!(out, "true").unwrap();
        }
        [AttrChunk::Static(value)] => {
            write!(out, "{}", js_string_literal(value)).unwrap();
        }
        [AttrChunk::Expr(expr)] => {
            write!(out, "attrValue({})", expr_to_js(expr, scope)).unwrap();
        }
        _ => {
            write!(out, "concat(").unwrap();
            for (i, chunk) in chunks.iter().enumerate() {
                if i > 0 {
                    write!(out, ", ").unwrap();
                }
                match chunk {
                    AttrChunk::Static(value) => {
                        write!(out, "{}", js_string_literal(value)).unwrap();
                    }
                    AttrChunk::Expr(expr) => {
                        write!(out, "{}", expr_to_js(expr, scope)).unwrap();
                    }
                }
            }
            write!(out, ")").unwrap();
        }
    }

    Ok(())
}

fn write_children(
    out: &mut String,
    children: &[Node],
    scope: &Scope,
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

    if non_empty.len() == 1 && !is_if_node(non_empty[0]) {
        write_node(out, non_empty[0], scope, indent + 1)?;
        return Ok(());
    }

    writeln!(out, "[").unwrap();

    let mut i = 0;
    while i < non_empty.len() {
        let child = non_empty[i];
        if is_if_node(child) {
            let chain_start = i;
            let mut chain_end = chain_start + 1;
            while chain_end < non_empty.len() && is_else_node(non_empty[chain_end]) {
                chain_end += 1;
            }
            write_indent(out, indent + 1);
            write_if_chain(out, &non_empty[chain_start..chain_end], scope, indent + 1)?;
            if chain_end < non_empty.len() {
                write!(out, ",").unwrap();
            }
            writeln!(out).unwrap();
            i = chain_end;
        } else {
            write_indent(out, indent + 1);
            write_node(out, child, scope, indent + 1)?;
            write!(out, ",").unwrap();
            writeln!(out).unwrap();
            i += 1;
        }
    }

    write_indent(out, indent);
    write!(out, "]").unwrap();

    Ok(())
}

fn write_if_chain(
    out: &mut String,
    chain: &[&Node],
    scope: &Scope,
    indent: usize,
) -> Result<(), JsCodegenError> {
    let mut ends_with_else = false;

    for (i, node) in chain.iter().enumerate() {
        let is_last = i + 1 == chain.len();
        let (condition, stripped) = match node {
            Node::Element(el) => {
                let condition = if el.has_directive("else") {
                    None
                } else {
                    el.directives.iter().find_map(|d| match d {
                        Directive::If(expr) | Directive::ElseIf(expr) => Some(expr.clone()),
                        _ => None,
                    })
                };
                let mut stripped = el.clone();
                stripped.directives.retain(|d| {
                    !matches!(d, Directive::If(_) | Directive::ElseIf(_) | Directive::Else)
                });
                (condition, Node::Element(stripped))
            }
            _ => {
                return Err(JsCodegenError::UnsupportedNode {
                    what: ":else-if/:else on non-element",
                });
            }
        };

        ends_with_else = condition.is_none();

        if i > 0 {
            write_indent(out, indent + 1);
            write!(out, "  : ").unwrap();
        }

        if let Some(expr) = condition {
            write!(out, "truthy({}) ? ", expr_to_js(&expr, scope)).unwrap();
            write_node(out, &stripped, scope, indent + 1)?;
            if !is_last {
                writeln!(out).unwrap();
            }
        } else {
            write_node(out, &stripped, scope, indent + 1)?;
        }
    }

    if !ends_with_else {
        if chain.len() > 1 {
            writeln!(out).unwrap();
            write_indent(out, indent + 1);
            write!(out, "  : null").unwrap();
        } else {
            write!(out, " : null").unwrap();
        }
    }

    Ok(())
}

fn write_text(out: &mut String, chunks: &[TextChunk], scope: &Scope) -> Result<(), JsCodegenError> {
    match chunks {
        [] => {
            write!(out, "\"\"").unwrap();
            Ok(())
        }
        [TextChunk::Static(value)] => {
            write!(out, "{}", js_string_literal(value)).unwrap();
            Ok(())
        }
        _ => {
            write!(out, "concat(").unwrap();
            for (i, chunk) in chunks.iter().enumerate() {
                if i > 0 {
                    write!(out, ", ").unwrap();
                }
                match chunk {
                    TextChunk::Static(value) => {
                        write!(out, "{}", js_string_literal(value)).unwrap();
                    }
                    TextChunk::Expr(expr) => {
                        write!(out, "{}", expr_to_js(expr, scope)).unwrap();
                    }
                }
            }
            write!(out, ")").unwrap();
            Ok(())
        }
    }
}

fn expr_to_js(expr: &Expr, scope: &Scope) -> String {
    match expr {
        Expr::Literal(value) => value_to_js(value),
        Expr::Path(segments) => path_to_js(segments, scope),
        Expr::Not(inner) => format!("not({})", expr_to_js(inner, scope)),
        Expr::Or(left, right) => format!(
            "or({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::And(left, right) => format!(
            "and({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Eq(left, right) => format!(
            "equal({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Ne(left, right) => format!(
            "not(equal({}, {}))",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Lt(left, right) => format!(
            "less({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Le(left, right) => format!(
            "lessEqual({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Gt(left, right) => format!(
            "greater({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Ge(left, right) => format!(
            "greaterEqual({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Coalesce(left, right) => format!(
            "coalesce({}, {})",
            expr_to_js(left, scope),
            expr_to_js(right, scope)
        ),
        Expr::Call { name, args } => {
            let args_js = args
                .iter()
                .map(|arg| expr_to_js(arg, scope))
                .collect::<Vec<_>>()
                .join(", ");
            format!("call_{name}({args_js})")
        }
    }
}

fn path_to_js(segments: &[PathSegment], scope: &Scope) -> String {
    let root = match &segments[0] {
        PathSegment::Ident(name) => name.clone(),
        PathSegment::Index(_) => return "null".to_string(),
    };

    if segments.len() == 1 && scope.base(&root).is_some() {
        return root;
    }

    if let Some(base) = scope.base(&root) {
        let rest = join_path_segments(&segments[1..]);
        format!("get({base}, \"{rest}\")")
    } else {
        format!("get(model, \"{}\")", join_path_segments(segments))
    }
}

fn join_path_segments(segments: &[PathSegment]) -> String {
    segments
        .iter()
        .map(|segment| match segment {
            PathSegment::Ident(name) => name.clone(),
            PathSegment::Index(i) => i.to_string(),
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn value_to_js(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(true) => "true".to_string(),
        Value::Bool(false) => "false".to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Str(s) => js_string_literal(s),
        Value::List(items) => {
            let parts: Vec<String> = items.iter().map(value_to_js).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Map(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", js_key(k), value_to_js(v)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
    }
}

fn is_if_node(node: &Node) -> bool {
    matches!(
        node,
        Node::Element(el) if el.has_directive("if") && !el.has_directive("each")
    )
}

fn is_else_node(node: &Node) -> bool {
    matches!(
        node,
        Node::Element(el) if (el.has_directive("else-if") || el.has_directive("else"))
            && !el.has_directive("each")
    )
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

        assert!(js.contains("import {"));
        assert!(js.contains("h,"));
        assert!(js.contains("from \"@insular/runtime\""));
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

        let template = analyze(&std::fs::read_to_string(&test_path).unwrap(), &test_path).unwrap();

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
    fn text_interpolation() {
        let template = analyze_component("<p>Hello {{ user.name }}</p>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("concat(\"Hello \", get(model, \"user.name\"))"));
    }

    #[test]
    fn attribute_interpolation() {
        let template = analyze_component("<a href=\"/u/{{ user.id }}\">Profile</a>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("href: concat(\"/u/\", get(model, \"user.id\"))"));
    }

    #[test]
    fn single_expr_attribute() {
        let template = analyze_component("<button disabled=\"{{ active }}\">Go</button>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("disabled: attrValue(get(model, \"active\"))"));
    }

    #[test]
    fn html_directive() {
        let template = analyze_component("<div :html=\"trusted\"></div>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("return h(\"div\", {}, raw(get(model, \"trusted\")))"));
    }

    #[test]
    fn if_directive() {
        let template = analyze_component("<p :if=\"show\">visible</p>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("truthy(get(model, \"show\")) ? h(\"p\", {}, \"visible\") : null"));
    }

    #[test]
    fn if_else_chain() {
        let template =
            analyze_component("<div><p :if=\"a\">A</p><p :else-if=\"b\">B</p><p :else>C</p></div>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("truthy(get(model, \"a\")) ? h(\"p\", {}, \"A\")"));
        assert!(js.contains(": truthy(get(model, \"b\")) ? h(\"p\", {}, \"B\")"));
        assert!(js.contains(": h(\"p\", {}, \"C\")"));
    }

    #[test]
    fn each_directive() {
        let template = analyze_component("<ul><li :each=\"item in items\">{{ item }}</li></ul>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains(
            "toList(get(model, \"items\")).map((item, _i) => h(\"li\", {}, concat(item)))"
        ));
    }

    #[test]
    fn each_with_index() {
        let template =
            analyze_component("<ul><li :each=\"(item, i) in items\">{{ i }}: {{ item }}</li></ul>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains(
            "toList(get(model, \"items\")).map((item, i) => h(\"li\", {}, concat(i, \": \", item)))"
        ));
    }

    #[test]
    fn expression_operators() {
        let template = analyze_component("<p :if=\"a || b && !c\">ok</p>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains(
            "truthy(or(get(model, \"a\"), and(get(model, \"b\"), not(get(model, \"c\")))))"
        ));
    }

    #[test]
    fn each_local_in_attribute_and_text() {
        let template = analyze_component(
            "<ul><li :each=\"item in items\" class=\"{{ item.type }}\">{{ item.name }}</li></ul>",
        );
        let js = generate_view(&template).unwrap();

        assert!(js.contains("toList(get(model, \"items\")).map((item, _i) => h(\"li\", { class: attrValue(get(item, \"type\")) }, concat(get(item, \"name\"))))"));
    }

    #[test]
    fn nested_each_shadows_outer_binding() {
        let template = analyze_component(
            "<ul><li :each=\"item in items\"><span :each=\"sub in item.subs\">{{ sub }}</span></li></ul>",
        );
        let js = generate_view(&template).unwrap();

        assert!(js.contains("toList(get(model, \"items\")).map((item, _i) => h(\"li\", {}, toList(get(item, \"subs\")).map((sub, _i) => h(\"span\", {}, concat(sub)))))"));
    }

    #[test]
    fn if_each_combined() {
        let template =
            analyze_component("<ul><li :if=\"show\" :each=\"item in items\">{{ item }}</li></ul>");
        let js = generate_view(&template).unwrap();
        eprintln!("{js}");

        assert!(js.contains(
            "toList(get(model, \"items\")).map((item, _i) => truthy(get(model, \"show\")) ? h(\"li\", {}, concat(item)) : null)"
        ));
    }

    #[test]
    fn attribute_boolean_expr() {
        let template = analyze_component("<button disabled=\"{{ count > 0 }}\">Go</button>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("disabled: attrValue(greater(get(model, \"count\"), 0))"));
    }

    #[test]
    fn if_else_chain_no_double_wrap() {
        let template =
            analyze_component("<div><p :if=\"a\">A</p><p :else-if=\"b\">B</p><p :else>C</p></div>");
        let js = generate_view(&template).unwrap();

        assert!(js.contains("truthy(get(model, \"a\")) ? h(\"p\", {}, \"A\")"));
        assert!(!js.contains("truthy(get(model, \"a\")) ? truthy(get(model, \"a\"))"));
    }

    #[test]
    fn salt_binding_renders_as_data_attribute() {
        let template =
            analyze_component(r#"<button @click="toggle('.menu','open')">Open</button>"#);
        let js = generate_view(&template).unwrap();

        assert!(js.contains("data-insular-salt-click"));
        assert!(js.contains("toggle"));
        assert!(js.contains(".menu"));
        assert!(js.contains("open"));
    }

    #[test]
    fn generated_directive_demo_fixture_matches_checked_in_view() {
        let html_path = Path::new("../../js/runtime/tests/fixtures/directive-demo.html");
        let view_path = Path::new("../../js/runtime/tests/fixtures/directive-demo-view.js");

        let source = std::fs::read_to_string(html_path).expect("read fixture html");
        let expected = std::fs::read_to_string(view_path).expect("read fixture view");

        let template = analyze(&source, html_path).expect("analyze fixture html");
        let generated = generate_view(&template).expect("generate view");

        assert_eq!(generated, expected);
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
