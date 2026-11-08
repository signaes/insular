//! Runtime code generation: helpers that evaluate props/locals at render time.
//!
//! These methods emit private helper functions inside the generated builder
//! `impl`. They are called from `Expr::Eval` nodes that the static lowering
//! path inserted whenever a template fragment depends on runtime data.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::{ComponentCall, Directive, Element, Node};

use super::{has_runtime_directives, is_if_lead, text_chunk_tokens};

mod attr;
mod branch;
mod component;
mod each;
mod html;
mod island;

impl super::Codegen {
    pub(crate) fn element_helper(&mut self, key: &str, el: &Element) -> TokenStream2 {
        let key_ident = Ident::new(key, Span::call_site());
        let body = self.build_element_runtime(el);
        quote! {
            fn #key_ident(
                props: &::insular::Props,
                slots: &::insular::Slots,
                locals: &::insular::Props,
            ) -> ::insular::mrk_components::PropType {
                ::insular::mrk_components::PropType::Nodes(#body)
            }
        }
    }

    pub(crate) fn build_element_runtime(&mut self, el: &Element) -> TokenStream2 {
        if el.directives.iter().any(|d| matches!(d, Directive::If(_))) {
            return self.build_branch_runtime(el);
        }

        if let Some(Directive::Each {
            binding,
            index,
            expr,
        }) = el
            .directives
            .iter()
            .find(|d| matches!(d, Directive::Each { .. }))
        {
            return self.build_each_runtime(el, binding, index.as_deref(), expr);
        }

        if let Some(Directive::Html(expr)) = el
            .directives
            .iter()
            .find(|d| matches!(d, Directive::Html(_)))
        {
            return self.build_html_runtime(el, expr);
        }

        if let Some(Directive::Island(name)) = el
            .directives
            .iter()
            .find(|d| matches!(d, Directive::Island(_)))
        {
            return self.build_island_runtime(el, name);
        }

        self.render_element_runtime(el)
    }

    pub(crate) fn render_element_runtime(&mut self, el: &Element) -> TokenStream2 {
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

        quote! {
            {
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
                ::std::vec::Vec::from([::insular::insular_core::value::Node::Element(::insular::insular_core::value::Element {
                    name: ::std::borrow::Cow::Owned(#name.to_string()),
                    attributes: __attrs,
                    children: __children,
                })])
            }
        }
    }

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
        if nodes.len() == 1 && !is_if_lead(&nodes[0]) {
            return self.render_node_runtime(&nodes[0]);
        }

        let mut stmts = Vec::new();
        let mut i = 0;
        while i < nodes.len() {
            if is_if_lead(&nodes[i]) {
                let (len, branch) = self.render_branch_inline(&nodes[i..]);
                stmts.push(quote! { __acc.extend(#branch); });
                i += len;
            } else if super::is_branch_continuation(&nodes[i]) {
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

    pub(crate) fn render_component_runtime(&mut self, call: &ComponentCall) -> TokenStream2 {
        let key = self.fresh_synth();
        let helper = self.component_helper(&key, call);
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
    }
}
