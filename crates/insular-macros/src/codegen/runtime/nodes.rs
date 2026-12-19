//! Runtime code generation for individual nodes and node lists.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::Node;

use super::super::{
    has_runtime_directives, is_if_lead, is_single_non_branch_node, text_chunk_tokens,
};

impl super::super::Codegen {
    pub(crate) fn render_node_runtime(&mut self, node: &Node) -> TokenStream2 {
        match node {
            Node::Raw(raw) => self.render_mrk_node(raw),
            Node::Doctype(decl) => {
                let decl = decl.as_str();
                quote! { ::std::vec::Vec::from([::insular::insular_core::value::Node::Raw(::std::borrow::Cow::Borrowed(#decl))]) }
            }
            Node::Comment(content) => {
                let comment = format!("<!--{content}-->");
                quote! { ::std::vec::Vec::from([::insular::insular_core::value::Node::Raw(::std::borrow::Cow::Owned(#comment))]) }
            }
            Node::Text(chunks) => {
                let chunks_tokens = chunks.iter().map(text_chunk_tokens);
                quote! {
                    ::insular::codegen::render_text_node(&[#(#chunks_tokens),*], props, locals)
                        .map(|n| ::std::vec::Vec::from([n]))
                        .unwrap_or_default()
                }
            }
            Node::Element(el) => {
                if has_runtime_directives(el) {
                    let key = self.fresh_synth();
                    let helper = self.element_helper(&key, el);
                    self.helpers.push(helper);
                    let key_ident = Ident::new(&key, Span::call_site());
                    quote! {
                        {
                            let v = Self::#key_ident(props, slots, locals);

                            match v {
                                ::insular::mrk_components::PropType::Nodes(nodes) => nodes,
                                _ => ::std::vec::Vec::new(),
                            }
                        }
                    }
                } else {
                    self.render_element_runtime(el)
                }
            }
            Node::Component(call) => self.render_component_runtime(call),
        }
    }

    pub(crate) fn render_nodes_runtime(&mut self, nodes: &[Node]) -> TokenStream2 {
        if nodes.is_empty() {
            return quote! { ::std::vec::Vec::new() };
        }

        if is_single_non_branch_node(nodes) {
            return self.render_node_runtime(&nodes[0]);
        }

        let mut stmts = Vec::new();
        let mut i = 0;

        while i < nodes.len() {
            if is_if_lead(&nodes[i]) {
                let (len, branch) = self.render_branch_inline(&nodes[i..]);
                stmts.push(quote! { __acc.extend(#branch); });
                i += len;
            } else if super::super::is_branch_continuation(&nodes[i]) {
                i += 1;
            } else {
                let node_expr = self.render_node_runtime(&nodes[i]);
                stmts.push(quote! { __acc.extend(#node_expr); });
                i += 1;
            }
        }

        quote! {
            {
                let mut __acc: ::std::vec::Vec<::insular::Node> = ::std::vec::Vec::new();
                #(#stmts)*
                __acc
            }
        }
    }
}
