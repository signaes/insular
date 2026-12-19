//! Predicates over analyzed template nodes and expressions.

use insular_core::expr::{Expr as InsularExpr, PathSegment};
use insular_core::template::ast::{AttrChunk, Directive, Element, Node};

/// Borrow the element behind a node, if it is one.
pub(crate) fn as_element(node: &Node) -> Option<&Element> {
    match node {
        Node::Element(el) => Some(el),
        _ => None,
    }
}

/// Whether an element uses any directive that requires runtime evaluation.
pub(crate) fn has_runtime_directives(el: &Element) -> bool {
    el.directives.iter().any(|d| {
        matches!(
            d,
            Directive::If(_)
                | Directive::ElseIf(_)
                | Directive::Else
                | Directive::Each { .. }
                | Directive::Html(_)
                | Directive::Island(_)
                | Directive::Bridge(_)
                | Directive::BridgeStream(_)
        )
    })
}

/// Whether an element has dynamic attributes or salt bindings that must be
/// evaluated at runtime.
pub(crate) fn has_dynamic_content(el: &Element) -> bool {
    !el.salt.is_empty()
        || el
            .attributes
            .iter()
            .any(|a| a.value.iter().any(|c| matches!(c, AttrChunk::Expr(_))))
}

/// Whether an element needs a runtime helper to render.
pub(crate) fn needs_runtime_element(el: &Element) -> bool {
    has_runtime_directives(el) || has_dynamic_content(el)
}

/// True when a node is the lead of an `:if`/`:else-if`/`:else` branch chain.
pub(crate) fn is_if_lead(node: &Node) -> bool {
    matches!(
        node,
        Node::Element(el) if el.directives.iter().any(|d| matches!(d, Directive::If(_)))
    )
}

/// True when a node is an `:else-if` or `:else` continuation.
pub(crate) fn is_branch_continuation(node: &Node) -> bool {
    matches!(
        node,
        Node::Element(el)
            if el.directives
                .iter()
                .any(|d| matches!(d, Directive::ElseIf(_) | Directive::Else))
    )
}

/// True when the node at `index` exists and continues a branch chain.
pub(crate) fn is_branch_continuation_at(nodes: &[Node], index: usize) -> bool {
    index < nodes.len() && is_branch_continuation(&nodes[index])
}

/// True when the slice holds exactly one node and it is not a branch lead.
pub(crate) fn is_single_non_branch_node(nodes: &[Node]) -> bool {
    nodes.len() == 1 && !is_if_lead(&nodes[0])
}

/// If `expr` is a simple path `key` or `key.nested.path`, return the first
/// segment and the remaining segments. Used to choose cheap `Expr::Prop`/`Eval`
/// forms before falling back to a runtime helper.
pub(crate) fn simple_path(expr: &InsularExpr) -> Option<(&str, Vec<&str>)> {
    match expr {
        InsularExpr::Path(segments) if !segments.is_empty() => {
            let mut rest = Vec::new();

            for seg in segments.iter().skip(1) {
                match seg {
                    PathSegment::Ident(s) => rest.push(s.as_str()),
                    PathSegment::Index(_) => return None,
                }
            }

            match &segments[0] {
                PathSegment::Ident(s) => Some((s.as_str(), rest)),
                PathSegment::Index(_) => None,
            }
        }
        _ => None,
    }
}
