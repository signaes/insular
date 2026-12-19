use super::*;

/// Build a salt/bridge data attribute value from a raw directive string.
pub fn bridge_directive_value(raw: &str) -> String {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return "{}".to_string();
    }

    if trimmed.starts_with('{') {
        return trimmed.to_string();
    }
    let mut map = BTreeMap::new();
    map.insert("target".to_string(), Value::from(trimmed.to_string()));
    json::encode(&Value::Map(map))
}

/// Build a JSON value for a salt binding.
pub fn salt_binding_value(binding: &SaltBinding) -> String {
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
    json::encode(&Value::Map(map))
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
                ScopeKind::Parent => "parent",
                ScopeKind::Closest => "closest",
                ScopeKind::Children => "children",
                ScopeKind::Siblings => "siblings",
            };
            let mut scope = BTreeMap::new();
            scope.insert("kind".to_string(), Value::from(kind_str));

            if let Some(selector) = selector {
                scope.insert("selector".to_string(), Value::Str(selector.clone().into()));
            }
            let mut obj = BTreeMap::new();
            obj.insert("_salt_scope".to_string(), Value::Map(scope));
            Value::Map(obj)
        }
    }
}
