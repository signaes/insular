//! Lower the analyzed template AST into a static `mrk_components::Expr` tree.
//!
//! Static nodes become literal `Expr` variants. Anything that depends on props
//! (interpolation, directives, dynamic attributes, component calls) becomes an
//! `Expr::Eval` that delegates to a private helper method.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::Node;

use super::Codegen;
use super::branch_condition_tokens;

mod attribute;
mod component;
mod element;
mod raw;
mod text;

impl Codegen {
    pub(crate) fn lower_nodes(&mut self, nodes: &[Node]) -> TokenStream2 {
        if nodes.is_empty() {
            return quote! {
                ::insular::mrk_components::Expr::List(::std::vec::Vec::new())
            };
        }

        if nodes.len() == 1 {
            return self.lower_node(&nodes[0]);
        }

        let items = self.lower_node_list(nodes);
        quote! {
            ::insular::mrk_components::Expr::List(::std::vec![
                #(::std::boxed::Box::new(#items)),*
            ])
        }
    }

    fn lower_node_list(&mut self, nodes: &[Node]) -> Vec<TokenStream2> {
        use super::{is_branch_continuation, is_if_lead};

        let mut items = Vec::new();
        let mut i = 0;

        while i < nodes.len() {
            if is_if_lead(&nodes[i]) {
                let (len, expr) = self.lower_branch(&nodes[i..]);
                items.push(expr);
                i += len;
            } else if is_branch_continuation(&nodes[i]) {
                // Orphan :else/:else-if with no matching :if; the
                // interpreter skips these.
                i += 1;
            } else {
                items.push(self.lower_node(&nodes[i]));
                i += 1;
            }
        }
        items
    }

    fn lower_branch(&mut self, nodes: &[Node]) -> (usize, TokenStream2) {
        use super::is_branch_continuation_at;

        let mut len = 1;

        while is_branch_continuation_at(nodes, len) {
            len += 1;
        }

        let key = self.fresh_synth();
        let key_ident = Ident::new(&key, Span::call_site());

        let mut chain = TokenStream2::new();

        for (offset, el) in nodes[..len]
            .iter()
            .filter_map(super::as_element)
            .enumerate()
        {
            let cond_tokens = branch_condition_tokens(el);
            let body = self.render_element_runtime(el);
            let prefix = if offset == 0 {
                quote! {}
            } else {
                quote! { else }
            };
            chain.extend(quote! {
                #prefix if #cond_tokens { __branch = #body; }
            });
        }

        let helper = quote! {
            fn #key_ident(
                props: &::insular::Props,
                _slots: &::insular::Slots,
                locals: &::insular::Props,
            ) -> ::insular::mrk_components::PropType {
                ::insular::mrk_components::PropType::Nodes({
                    let mut __branch: ::std::vec::Vec<::insular::Node> = ::std::vec::Vec::new();

                    #chain else {
                        __branch = ::std::vec::Vec::new();
                    }
                    __branch
                })
            }
        };
        self.helpers.push(helper);

        let expr = quote! {
            ::insular::mrk_components::Expr::Eval {
                key: ::std::borrow::Cow::Borrowed(stringify!(#key_ident)),
                path: ::std::vec::Vec::new(),
            }
        };
        (len, expr)
    }

    fn lower_node(&mut self, node: &Node) -> TokenStream2 {
        match node {
            Node::Raw(raw) => self.lower_raw_node(raw),
            Node::Doctype(decl) => {
                let decl = decl.as_str();
                quote! {
                    ::insular::mrk_components::Expr::Raw(::std::borrow::Cow::Borrowed(#decl))
                }
            }
            Node::Comment(content) => {
                let comment = format!("<!--{content}-->");
                quote! {
                    ::insular::mrk_components::Expr::Raw(::std::borrow::Cow::Owned(#comment))
                }
            }
            Node::Text(chunks) => self.lower_text(chunks),
            Node::Element(el) => self.lower_element(el),
            Node::Component(call) => self.lower_component(call),
        }
    }
}
