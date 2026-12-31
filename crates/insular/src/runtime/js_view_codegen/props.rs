use super::expr::expr_to_js;
use super::js::{js_key, js_string_literal};
use super::*;

pub(super) fn write_props(
    out: &mut String,
    attributes: &[Attribute],
    salt: &[SaltBinding],
    scope: &Scope,
) -> Result<(), JsCodegenError> {
    if has_no_props(attributes, salt) {
        let _ = write!(out, "{{}}");
        return Ok(());
    }

    let _ = write!(out, "{{ ");

    for (i, attr) in attributes.iter().enumerate() {
        if i > 0 {
            let _ = write!(out, ", ");
        }

        let _ = write!(out, "{}: ", js_key(&attr.name));
        write_attr_value(out, &attr.name, &attr.value, scope)?;
    }

    for binding in salt {
        if !attributes.is_empty() {
            let _ = write!(out, ", ");
        }

        let _ = write!(
            out,
            "\"data-insular-salt-{event}\": {value}",
            event = binding.event,
            value = js_string_literal(&salt_binding_value(binding))
        );
    }

    let _ = write!(out, " }}");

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

fn has_no_props(attributes: &[Attribute], salt: &[SaltBinding]) -> bool {
    attributes.is_empty() && salt.is_empty()
}

fn write_attr_value(
    out: &mut String,
    name: &str,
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
        [AttrChunk::Expr(expr)] if name == "class" => {
            let _ = write!(out, "normalizeClass({})", expr_to_js(expr, scope));
        }
        [AttrChunk::Expr(expr)] => {
            let _ = write!(out, "attrValue({})", expr_to_js(expr, scope));
        }
        _ => {
            let _ = write!(out, "concat(");

            for (i, chunk) in chunks.iter().enumerate() {
                if i > 0 {
                    let _ = write!(out, ", ");
                }

                match chunk {
                    AttrChunk::Static(value) => {
                        let _ = write!(out, "{}", js_string_literal(value));
                    }
                    AttrChunk::Expr(expr) if name == "class" => {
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
