//! Convert `insular` expressions and compile-time values into token streams.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::Value;
use insular_core::expr::{Expr as InsularExpr, PathSegment};

/// Render an `insular` expression as a runtime `insular_core::expr::Expr`
/// constructor.
pub(crate) fn expr_tokens(expr: &InsularExpr) -> TokenStream2 {
    match expr {
        InsularExpr::Literal(value) => {
            let value_tokens = value_tokens(value);
            quote! {
                ::insular::insular_core::expr::Expr::Literal(#value_tokens)
            }
        }
        InsularExpr::Path(segments) => {
            let segs = segments.iter().map(path_segment_tokens);
            quote! {
                ::insular::insular_core::expr::Expr::Path(::std::vec![#(#segs),*])
            }
        }
        InsularExpr::Not(inner) => {
            let inner = expr_tokens(inner);
            quote! {
                ::insular::insular_core::expr::Expr::Not(::std::boxed::Box::new(#inner))
            }
        }
        InsularExpr::Or(left, right) => binary_expr_tokens("Or", left, right),
        InsularExpr::And(left, right) => binary_expr_tokens("And", left, right),
        InsularExpr::Eq(left, right) => binary_expr_tokens("Eq", left, right),
        InsularExpr::Ne(left, right) => binary_expr_tokens("Ne", left, right),
        InsularExpr::Lt(left, right) => binary_expr_tokens("Lt", left, right),
        InsularExpr::Le(left, right) => binary_expr_tokens("Le", left, right),
        InsularExpr::Gt(left, right) => binary_expr_tokens("Gt", left, right),
        InsularExpr::Ge(left, right) => binary_expr_tokens("Ge", left, right),
        InsularExpr::Coalesce(left, right) => binary_expr_tokens("Coalesce", left, right),
        InsularExpr::Conditional {
            test,
            consequent,
            alternate,
        } => {
            let test = expr_tokens(test);
            let consequent = expr_tokens(consequent);
            let alternate = expr_tokens(alternate);
            quote! {
                ::insular::insular_core::expr::Expr::Conditional {
                    test: ::std::boxed::Box::new(#test),
                    consequent: ::std::boxed::Box::new(#consequent),
                    alternate: ::std::boxed::Box::new(#alternate),
                }
            }
        }
        InsularExpr::Array(items) => {
            let items = items.iter().map(expr_tokens);
            quote! {
                ::insular::insular_core::expr::Expr::Array(::std::vec![#(#items),*])
            }
        }
        InsularExpr::Object(entries) => {
            let entries = entries.iter().map(|(key, value)| {
                let key = key.as_str();
                let value = expr_tokens(value);
                quote! { map.insert(::std::string::String::from(#key), #value); }
            });
            quote! {
                {
                    let mut map: ::std::collections::BTreeMap<::std::string::String, ::insular::insular_core::expr::Expr> = ::std::collections::BTreeMap::new();
                    #(#entries)*
                    ::insular::insular_core::expr::Expr::Object(map)
                }
            }
        }
        InsularExpr::Call { name, args } => {
            let name = name.as_str();
            let args = args.iter().map(expr_tokens);
            quote! {
                ::insular::insular_core::expr::Expr::Call {
                    name: ::std::string::String::from(#name),
                    args: ::std::vec![#(#args),*],
                }
            }
        }
    }
}

fn binary_expr_tokens(variant: &str, left: &InsularExpr, right: &InsularExpr) -> TokenStream2 {
    let left = expr_tokens(left);
    let right = expr_tokens(right);
    let variant = Ident::new(variant, Span::call_site());
    quote! {
        ::insular::insular_core::expr::Expr::#variant(
            ::std::boxed::Box::new(#left),
            ::std::boxed::Box::new(#right)
        )
    }
}

fn path_segment_tokens(seg: &PathSegment) -> TokenStream2 {
    match seg {
        PathSegment::Ident(s) => {
            quote! { ::insular::insular_core::expr::PathSegment::Ident(::std::string::String::from(#s)) }
        }
        PathSegment::Index(n) => {
            let n = *n;
            quote! { ::insular::insular_core::expr::PathSegment::Index(#n) }
        }
    }
}

/// Render a compile-time `Value` as a runtime `Value` constructor.
pub(crate) fn value_tokens(value: &Value) -> TokenStream2 {
    match value {
        Value::Null => quote! { ::insular::Value::Null },
        Value::Bool(b) => {
            let b = *b;
            quote! { ::insular::Value::Bool(#b) }
        }
        Value::Int(n) => {
            let n = *n;
            quote! { ::insular::Value::Int(#n) }
        }
        Value::Float(f) => {
            let f = *f;
            quote! { ::insular::Value::Float(#f) }
        }
        Value::Str(s) => {
            let s = s.as_ref();
            quote! { ::insular::Value::from(#s) }
        }
        Value::List(items) => {
            let items = items.iter().map(value_tokens);
            quote! {
                ::insular::Value::List(::std::vec![#(#items),*])
            }
        }
        Value::Map(map) => {
            let entries = map.iter().map(|(k, v)| {
                let k = k.as_str();
                let v = value_tokens(v);
                quote! { map.insert(::std::string::String::from(#k), #v); }
            });
            quote! {
                {
                    let mut map: ::std::collections::BTreeMap<::std::string::String, ::insular::Value> = ::std::collections::BTreeMap::new();
                    #(#entries)*
                    ::insular::Value::Map(map)
                }
            }
        }
    }
}
