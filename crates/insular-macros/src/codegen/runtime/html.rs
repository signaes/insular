//! Runtime code generation for the `:html` directive.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::expr::Expr as InsularExpr;
use insular_core::template::ast::Element;

use super::super::expr_tokens;

impl super::super::Codegen {
    pub(crate) fn build_html_runtime(&mut self, el: &Element, expr: &InsularExpr) -> TokenStream2 {
        let name = el.name.as_str();
        let attrs_tokens: ::std::vec::Vec<_> = el
            .attributes
            .iter()
            .map(|a| self.render_attribute_runtime(&a.name, &a.value))
            .collect();
        let salt_attrs_tokens: ::std::vec::Vec<_> = el
            .salt
            .iter()
            .map(|binding| self.render_salt_attribute_runtime(binding))
            .collect();
        let children = self.render_nodes_runtime(&el.children);
        let expr_tokens = expr_tokens(expr);
        quote! {
            {
                let raw = ::insular::codegen::eval_expr(&#expr_tokens, props, locals).to_text();
                let mut __attrs: ::std::vec::Vec<::insular::insular_core::value::Attribute> = ::std::vec::Vec::new();

                #(
                    if let Some(attr) = #attrs_tokens {
                        __attrs.push(attr);
                    }
                )*

                #(
                    if let Some(attr) = #salt_attrs_tokens {
                        __attrs.push(attr);
                    }
                )*

                let mut __children: ::std::vec::Vec<::insular::insular_core::value::Node> = ::std::vec::Vec::new();
                __children.extend(#children);
                __children.push(::insular::insular_core::value::Node::Raw(::std::borrow::Cow::Owned(raw)));
                ::std::vec::Vec::from([::insular::insular_core::value::Node::Element(::insular::insular_core::value::Element {
                    name: ::insular::insular_core::value::TagName::new(#name),
                    attributes: __attrs,
                    children: __children,
                })])
            }
        }
    }
}
