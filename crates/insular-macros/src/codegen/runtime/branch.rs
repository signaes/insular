//! Runtime code generation for `:if`/`:else-if`/`:else` branch chains.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::template::ast::{Directive, Element, Node};

use super::super::{expr_tokens, is_branch_continuation};

impl super::super::Codegen {
    pub(crate) fn build_branch_runtime(&mut self, lead_el: &Element) -> TokenStream2 {
        let condition = lead_el
            .directives
            .iter()
            .find_map(|d| match d {
                Directive::If(expr) | Directive::ElseIf(expr) => Some(expr),
                _ => None,
            })
            .expect("branch has condition");
        let condition_tokens = expr_tokens(condition);
        let then_body = self.render_element_runtime(lead_el);
        quote! {
            {
                let value = ::insular::codegen::eval_expr(&#condition_tokens, props, locals);
                if value.is_truthy() {
                    #then_body
                } else {
                    ::std::vec::Vec::new()
                }
            }
        }
    }

    pub(crate) fn render_branch_inline(&mut self, nodes: &[Node]) -> (usize, TokenStream2) {
        let mut len = 1;
        while len < nodes.len() && is_branch_continuation(&nodes[len]) {
            len += 1;
        }

        let mut chain = TokenStream2::new();
        for (offset, node) in nodes[..len].iter().enumerate() {
            let Node::Element(el) = node else {
                continue;
            };
            let is_else = el.directives.iter().any(|d| matches!(d, Directive::Else));
            let cond_tokens = if is_else {
                quote! { true }
            } else {
                let expr = el
                    .directives
                    .iter()
                    .find_map(|d| match d {
                        Directive::If(expr) | Directive::ElseIf(expr) => Some(expr),
                        _ => None,
                    })
                    .expect("branch lead has condition");
                let expr_tokens = expr_tokens(expr);
                quote! {
                    ::insular::codegen::eval_expr(&#expr_tokens, props, locals).is_truthy()
                }
            };
            let body = self.render_element_runtime(el);
            if offset == 0 {
                chain.extend(quote! { if #cond_tokens { __branch = #body; } });
            } else {
                chain.extend(quote! { else if #cond_tokens { __branch = #body; } });
            }
        }

        let expr = quote! {
            {
                let mut __branch: ::std::vec::Vec<::insular::Node> = ::std::vec::Vec::new();
                #chain else {
                    __branch = ::std::vec::Vec::new();
                }
                __branch
            }
        };
        (len, expr)
    }
}
