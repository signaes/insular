//! Convert `insular` AST expression/attribute/text chunks into token streams
//! that reconstruct the same AST at runtime.

use quote::quote;

use insular_core::Value;
use insular_core::template::ast::{AttrChunk, SaltArg, SaltBinding, TextChunk};
use insular_core::template::salt::ast::ScopeKind;

mod expr;

pub(crate) use expr::*;

/// Render a text chunk as a runtime `TextChunk` constructor.
pub(crate) fn text_chunk_tokens(chunk: &TextChunk) -> proc_macro2::TokenStream {
    match chunk {
        TextChunk::Static(s) => {
            quote! {
                ::insular::insular_core::template::ast::TextChunk::Static(::std::string::String::from(#s))
            }
        }
        TextChunk::Expr(expr) => {
            let expr_tokens = expr_tokens(expr);
            quote! {
                ::insular::insular_core::template::ast::TextChunk::Expr(#expr_tokens)
            }
        }
    }
}

/// Render an attribute chunk as a runtime `AttrChunk` constructor.
pub(crate) fn attr_chunk_tokens(chunk: &AttrChunk) -> proc_macro2::TokenStream {
    match chunk {
        AttrChunk::Static(s) => {
            quote! {
                ::insular::insular_core::template::ast::AttrChunk::Static(::std::string::String::from(#s))
            }
        }
        AttrChunk::Expr(expr) => {
            let expr_tokens = expr_tokens(expr);
            quote! {
                ::insular::insular_core::template::ast::AttrChunk::Expr(#expr_tokens)
            }
        }
    }
}

/// Build the JSON value stored in a salt data attribute.
pub(crate) fn salt_binding_value(binding: &SaltBinding) -> String {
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
    let mut map = std::collections::BTreeMap::new();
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
                ScopeKind::Parent => "parent",
                ScopeKind::Closest => "closest",
                ScopeKind::Children => "children",
                ScopeKind::Siblings => "siblings",
            };
            let mut scope = std::collections::BTreeMap::new();
            scope.insert("kind".to_string(), Value::from(kind_str));

            if let Some(selector) = selector {
                scope.insert("selector".to_string(), Value::from(selector.clone()));
            }
            let mut obj = std::collections::BTreeMap::new();
            obj.insert("_salt_scope".to_string(), Value::Map(scope));
            Value::Map(obj)
        }
    }
}
