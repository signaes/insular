use super::expr::expr_to_js;
use super::generate::write_node;
use super::js::{
    as_else_element, as_if_element, is_whitespace_only, js_string_literal, write_indent,
};
use super::*;

pub(super) fn write_children(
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
        let _ = write!(out, "[]");
        return Ok(());
    }

    if is_single_plain_node(&non_empty) {
        write_node(out, non_empty[0], scope, indent + 1)?;
        return Ok(());
    }

    let _ = writeln!(out, "[");

    let mut i = 0;

    while i < non_empty.len() {
        let child = non_empty[i];

        let Some(first) = as_if_element(child) else {
            write_indent(out, indent + 1);
            write_node(out, child, scope, indent + 1)?;
            let _ = write!(out, ",");
            let _ = writeln!(out);
            i += 1;
            continue;
        };

        let chain_start = i;
        let mut chain_end = chain_start + 1;
        let mut chain = vec![first];

        while chain_end < non_empty.len() {
            let Some(element) = as_else_element(non_empty[chain_end]) else {
                break;
            };
            chain.push(element);
            chain_end += 1;
        }
        write_indent(out, indent + 1);
        write_if_chain(out, &chain, scope, indent + 1)?;

        if chain_end < non_empty.len() {
            let _ = write!(out, ",");
        }
        let _ = writeln!(out);
        i = chain_end;
    }

    write_indent(out, indent);
    let _ = write!(out, "]");

    Ok(())
}

fn is_single_plain_node(nodes: &[&Node]) -> bool {
    nodes.len() == 1 && as_if_element(nodes[0]).is_none()
}

fn write_if_chain(
    out: &mut String,
    chain: &[&Element],
    scope: &Scope,
    indent: usize,
) -> Result<(), JsCodegenError> {
    let mut ends_with_else = false;

    for (i, el) in chain.iter().enumerate() {
        let is_last = i + 1 == chain.len();
        let condition = if el.has_directive("else") {
            None
        } else {
            el.directives.iter().find_map(|d| match d {
                Directive::If(expr) | Directive::ElseIf(expr) => Some(expr.clone()),
                _ => None,
            })
        };
        let mut stripped = (*el).clone();
        stripped
            .directives
            .retain(|d| !matches!(d, Directive::If(_) | Directive::ElseIf(_) | Directive::Else));
        let stripped = Node::Element(stripped);
        let (condition, stripped) = (condition, stripped);

        ends_with_else = condition.is_none();

        if i > 0 {
            write_indent(out, indent + 1);
            let _ = write!(out, "  : ");
        }

        match condition {
            Some(expr) => {
                let _ = write!(out, "truthy({}) ? ", expr_to_js(&expr, scope));
                write_node(out, &stripped, scope, indent + 1)?;

                if !is_last {
                    let _ = writeln!(out);
                }
            }
            None => {
                write_node(out, &stripped, scope, indent + 1)?;
            }
        }
    }

    if ends_with_else {
        return Ok(());
    }

    if chain.len() > 1 {
        let _ = writeln!(out);
        write_indent(out, indent + 1);
        let _ = write!(out, "  : null");
    } else {
        let _ = write!(out, " : null");
    }

    Ok(())
}

pub(super) fn write_text(
    out: &mut String,
    chunks: &[TextChunk],
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    match chunks {
        [] => {
            let _ = write!(out, "\"\"");
            Ok(())
        }
        [TextChunk::Static(value)] => {
            let _ = write!(out, "{}", js_string_literal(value));
            Ok(())
        }
        _ => {
            let _ = write!(out, "concat(");

            for (i, chunk) in chunks.iter().enumerate() {
                if i > 0 {
                    let _ = write!(out, ", ");
                }

                match chunk {
                    TextChunk::Static(value) => {
                        let _ = write!(out, "{}", js_string_literal(value));
                    }
                    TextChunk::Expr(expr) => {
                        let _ = write!(out, "{}", expr_to_js(expr, scope));
                    }
                }
            }
            let _ = write!(out, ")");
            Ok(())
        }
    }
}
