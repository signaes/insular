use super::children::{write_children, write_text};
use super::expr::expr_to_js;
use super::js::{is_whitespace_only, js_string_literal};
use super::motion_component::write_motion_component;
use super::props::write_props;
use super::*;
use insular_core::template::motion::MotionStyleMode;

/// Generate a JavaScript view module for a single-island component template.
///
/// The returned string is an ESM module that default-exports a
/// `view(model, send)` function returning a virtual DOM tree compatible with
/// the `@insular/runtime` package.
pub fn generate_view(template: &Template) -> Result<String, JsCodegenError> {
    generate_view_with_mode(template, MotionStyleMode::Stylesheet)
}

/// Generate a JavaScript view module using an explicit motion style mode.
///
/// In [`MotionStyleMode::Inline`] generated motion calls pass `"inline"` to
/// `motionVNode`; the default stylesheet mode keeps the two-argument call.
pub fn generate_view_with_mode(
    template: &Template,
    motion_styles: MotionStyleMode,
) -> Result<String, JsCodegenError> {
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
        "conditional",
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
        "normalizeClass",
        "not",
    ];

    if uses_motion(root) {
        imports.push("motionVNode");
    }

    imports.sort_by_key(|a| a.to_ascii_lowercase());
    let _ = writeln!(&mut out, "import {{");

    for name in imports {
        let _ = writeln!(&mut out, "  {name},");
    }
    let _ = writeln!(&mut out, "}} from \"@insular/runtime\";");
    let _ = writeln!(&mut out);
    let _ = writeln!(&mut out, "export default function view(model, send) {{");
    let _ = write!(&mut out, "  return ");
    let scope = Scope {
        motion_styles,
        ..Scope::default()
    };
    write_node(&mut out, root, &scope, 1)?;
    let _ = writeln!(&mut out, ";");
    let _ = writeln!(&mut out, "}}");

    Ok(out)
}

fn uses_motion(node: &Node) -> bool {
    match node {
        Node::Element(el) => el.children.iter().any(uses_motion),
        Node::Component(call) => {
            call.def.builtin == Some(BuiltinComponent::Motion)
                || call.default_slot.iter().any(uses_motion)
                || call
                    .named_slots
                    .values()
                    .any(|children| children.iter().any(uses_motion))
        }
        _ => false,
    }
}

pub(super) fn write_node(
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
        Node::Component(call)
            if call.island.is_none() && call.def.builtin == Some(BuiltinComponent::Motion) =>
        {
            write_motion_component(out, call, scope, indent)
        }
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

    let body_scope = match &each {
        Some((binding, index, _)) => {
            let s = scope.with(binding, binding);

            match index {
                Some(idx) => s.with(idx, idx),
                None => s,
            }
        }
        None => scope.clone(),
    };

    let mut body = if let Some(expr) = html_expr {
        let mut inner = String::new();
        let _ = write!(&mut inner, "h({}, ", js_string_literal(&el.name));
        write_props(&mut inner, &el.attributes, &el.salt, &body_scope)?;
        let _ = write!(&mut inner, ", raw({})", expr_to_js(&expr, &body_scope));
        let _ = write!(&mut inner, ")");
        inner
    } else {
        let mut inner = String::new();
        let _ = write!(&mut inner, "h({}, ", js_string_literal(&el.name));
        write_props(&mut inner, &el.attributes, &el.salt, &body_scope)?;
        let _ = write!(&mut inner, ", ");
        write_children(&mut inner, &el.children, &body_scope, indent + 1)?;
        let _ = write!(&mut inner, ")");
        inner
    };

    if let Some((binding, index, expr)) = each {
        let index_name = index.as_deref().unwrap_or("_i");
        body = match if_expr {
            Some(if_expr) => format!(
                "toList({}).map(({}, {}) => truthy({}) ? {} : null)",
                expr_to_js(&expr, scope),
                binding,
                index_name,
                expr_to_js(&if_expr, &body_scope),
                body
            ),
            None => format!(
                "toList({}).map(({}, {}) => {})",
                expr_to_js(&expr, scope),
                binding,
                index_name,
                body
            ),
        };
    } else if let Some(expr) = if_expr {
        body = format!("truthy({}) ? {} : null", expr_to_js(&expr, scope), body);
    }

    let _ = write!(out, "{body}");

    Ok(())
}
