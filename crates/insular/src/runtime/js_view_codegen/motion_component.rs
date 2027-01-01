use super::children::write_children;
use super::expr::expr_to_js;
use super::js::{js_key, js_string_literal};
use super::*;

pub(super) fn write_motion_component(
    out: &mut String,
    call: &ComponentCall,
    scope: &Scope,
    indent: usize,
) -> Result<(), JsCodegenError> {
    let each = call
        .directives
        .iter()
        .find_map(|directive| match directive {
            Directive::Each {
                binding,
                index,
                expr,
            } => Some((binding.clone(), index.clone(), expr.clone())),
            _ => None,
        });
    let if_expr = call
        .directives
        .iter()
        .find_map(|directive| match directive {
            Directive::If(expr) => Some(expr.clone()),
            _ => None,
        });
    let body_scope = match &each {
        Some((binding, index, _)) => {
            let scoped = scope.with(binding, binding);

            match index {
                Some(index_name) => scoped.with(index_name, index_name),
                None => scoped,
            }
        }
        None => scope.clone(),
    };
    let mut body = String::new();
    let _ = write!(&mut body, "motionVNode(");
    write_motion_props(&mut body, call, &body_scope)?;
    let _ = write!(&mut body, ", ");
    write_children(&mut body, &call.default_slot, &body_scope, indent + 1)?;

    if body_scope.motion_styles == MotionStyleMode::Inline {
        let _ = write!(&mut body, ", \"inline\"");
    }

    let _ = write!(&mut body, ")");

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

fn write_motion_props(
    out: &mut String,
    call: &ComponentCall,
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    let has_forwarded = !call.forwarded.is_empty();
    let has_props = !call.props.is_empty();

    if !has_forwarded && !has_props {
        let _ = write!(out, "{{}}");
        return Ok(());
    }

    let _ = write!(out, "{{ ");
    let mut first = true;

    for (name, chunks) in &call.props {
        if !first {
            let _ = write!(out, ", ");
        }
        first = false;
        let _ = write!(out, "{}: ", js_key(name));
        write_raw_value(out, chunks, scope)?;
    }

    for attr in &call.forwarded {
        if !first {
            let _ = write!(out, ", ");
        }
        first = false;
        let _ = write!(out, "{}: ", js_key(&attr.name));
        write_forwarded_value(out, attr, scope)?;
    }

    let _ = write!(out, " }}");
    Ok(())
}

fn write_raw_value(
    out: &mut String,
    chunks: &[AttrChunk],
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    match chunks {
        [] => {
            let _ = write!(out, "true");
        }
        [AttrChunk::Static(value)] if value.is_empty() => {
            let _ = write!(out, "true");
        }
        [AttrChunk::Static(value)] => {
            let _ = write!(out, "{}", js_string_literal(value));
        }
        [AttrChunk::Expr(expr)] => {
            let _ = write!(out, "{}", expr_to_js(expr, scope));
        }
        _ => {
            let _ = write!(out, "concat(");
            for (index, chunk) in chunks.iter().enumerate() {
                if index > 0 {
                    let _ = write!(out, ", ");
                }
                match chunk {
                    AttrChunk::Static(value) => {
                        let _ = write!(out, "{}", js_string_literal(value));
                    }
                    AttrChunk::Expr(expr) => {
                        let _ = write!(out, "{}", expr_to_js(expr, scope));
                    }
                }
            }
            let _ = write!(out, ")");
        }
    }
    Ok(())
}

fn write_forwarded_value(
    out: &mut String,
    attr: &Attribute,
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    match attr.value.as_slice() {
        [] => {
            let _ = write!(out, "true");
        }
        [AttrChunk::Static(value)] if value.is_empty() => {
            let _ = write!(out, "true");
        }
        [AttrChunk::Static(value)] => {
            let _ = write!(out, "{}", js_string_literal(value));
        }
        [AttrChunk::Expr(expr)] if attr.name == "class" => {
            let _ = write!(out, "normalizeClass({})", expr_to_js(expr, scope));
        }
        [AttrChunk::Expr(expr)] => {
            let _ = write!(out, "attrValue({})", expr_to_js(expr, scope));
        }
        _ => {
            let _ = write!(out, "concat(");
            for (index, chunk) in attr.value.iter().enumerate() {
                if index > 0 {
                    let _ = write!(out, ", ");
                }
                match chunk {
                    AttrChunk::Static(value) => {
                        let _ = write!(out, "{}", js_string_literal(value));
                    }
                    AttrChunk::Expr(expr) if attr.name == "class" => {
                        let _ = write!(out, "normalizeClass({})", expr_to_js(expr, scope));
                    }
                    AttrChunk::Expr(expr) => {
                        let _ = write!(out, "{}", expr_to_js(expr, scope));
                    }
                }
            }
            let _ = write!(out, ")");
        }
    }
    Ok(())
}
