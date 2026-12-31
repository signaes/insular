use super::js::{js_key, js_string_literal};
use super::*;

pub(super) fn expr_to_js(expr: &Expr, scope: &Scope) -> String {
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
        Expr::Conditional {
            test,
            consequent,
            alternate,
        } => format!(
            "conditional({}, {}, {})",
            expr_to_js(test, scope),
            expr_to_js(consequent, scope),
            expr_to_js(alternate, scope)
        ),
        Expr::Array(items) => {
            let parts: Vec<String> = items.iter().map(|item| expr_to_js(item, scope)).collect();
            format!("[{}]", parts.join(", "))
        }
        Expr::Object(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(key, value)| format!("{}: {}", js_key(key), expr_to_js(value, scope)))
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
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

    if is_single_scoped_segment(segments, scope, &root) {
        return root;
    }

    if let Some(base) = scope.base(&root) {
        let rest = join_path_segments(&segments[1..]);
        format!("get({base}, \"{rest}\")")
    } else {
        format!("get(model, \"{}\")", join_path_segments(segments))
    }
}

fn is_single_scoped_segment(segments: &[PathSegment], scope: &Scope, root: &str) -> bool {
    segments.len() == 1 && scope.base(root).is_some()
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
