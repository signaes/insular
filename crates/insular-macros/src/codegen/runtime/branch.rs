//! Runtime code generation for `:if`/`:else-if`/`:else` branch chains.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::template::ast::{Directive, Element, Node};

use super::super::{expr_tokens, is_branch_continuation_at};

/// Build the runtime condition expression for one element in a branch chain.
pub(crate) fn branch_condition_tokens(el: &Element) -> TokenStream2 {
    let is_else = el.directives.iter().any(|d| matches!(d, Directive::Else));

    if is_else {
        return quote! { true };
    }

    if let Some(expr) = el.directives.iter().find_map(|d| match d {
        Directive::If(expr) | Directive::ElseIf(expr) => Some(expr),
        _ => None,
    }) {
        let expr_tokens = expr_tokens(expr);
        return quote! {
            ::insular::codegen::eval_expr(&#expr_tokens, props, locals).is_truthy()
        };
    }

    quote! { false }
}

impl super::super::Codegen {
    pub(crate) fn build_branch_runtime(&mut self, lead_el: &Element) -> TokenStream2 {
        let Some(condition) = lead_el.directives.iter().find_map(|d| match d {
            Directive::If(expr) | Directive::ElseIf(expr) => Some(expr),
            _ => None,
        }) else {
            return quote! { ::std::vec::Vec::new() };
        };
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

        while is_branch_continuation_at(nodes, len) {
            len += 1;
        }

        let mut chain = TokenStream2::new();

        for (offset, el) in nodes[..len]
            .iter()
            .filter_map(super::super::as_element)
            .enumerate()
        {
            let cond_tokens = branch_condition_tokens(el);
            let body = self.render_element_runtime(el);
            let prefix = if offset == 0 {
                quote! {}
            } else {
                quote! { else }
            };
            chain.extend(quote! { #prefix if #cond_tokens { __branch = #body; } });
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
