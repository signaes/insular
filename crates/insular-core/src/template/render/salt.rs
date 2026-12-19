//! Rendering of salt bindings as `data-insular-salt-*` attributes.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::json;
use crate::template::ast::{SaltArg, SaltBinding};

pub(super) fn build_salt_attribute(binding: &SaltBinding) -> mrk::Attribute {
    let name = format!("data-insular-salt-{}", binding.event);
    let value = salt_binding_value(binding);
    mrk::Attribute::new(Cow::Owned(name)).value(value)
}

fn salt_binding_value(binding: &SaltBinding) -> String {
    let m = crate::Value::List(
        binding
            .modifiers
            .iter()
            .map(|s| crate::Value::from(s.clone()))
            .collect(),
    );

    let f = crate::Value::List(
        binding
            .filters
            .iter()
            .map(|s| crate::Value::from(s.clone()))
            .collect(),
    );

    let mut a_items = Vec::new();

    if let Some(action) = &binding.action {
        a_items.push(crate::Value::from(action.name.clone()));

        for arg in &action.args {
            a_items.push(salt_arg_value(arg));
        }
    }
    let a = crate::Value::List(a_items);

    let mut map = BTreeMap::new();
    map.insert("m".to_string(), m);
    map.insert("f".to_string(), f);
    map.insert("a".to_string(), a);

    json::encode(&crate::Value::Map(map))
}

fn salt_arg_value(arg: &SaltArg) -> crate::Value {
    match arg {
        SaltArg::String(s) => crate::Value::from(s.clone()),
        SaltArg::Strings(list) => {
            crate::Value::List(list.iter().map(|s| crate::Value::from(s.clone())).collect())
        }
        SaltArg::Object(s) => crate::Value::from(s.clone()),
        SaltArg::Scope { kind, selector } => {
            let kind_str = match kind {
                crate::template::ast::ScopeKind::Parent => "parent",
                crate::template::ast::ScopeKind::Closest => "closest",
                crate::template::ast::ScopeKind::Children => "children",
                crate::template::ast::ScopeKind::Siblings => "siblings",
            };
            let mut scope = BTreeMap::new();
            scope.insert("kind".to_string(), crate::Value::from(kind_str));

            if let Some(selector) = selector {
                scope.insert("selector".to_string(), crate::Value::from(selector.clone()));
            }
            let mut obj = BTreeMap::new();
            obj.insert("_salt_scope".to_string(), crate::Value::Map(scope));
            crate::Value::Map(obj)
        }
    }
}
