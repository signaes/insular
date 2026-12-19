//! Runtime attribute rendering and conversion of pre-built `mrk` nodes.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::template::ast::{AttrChunk, SaltBinding};
use insular_core::value::{Attribute, AttributeType, Node as MrkNode};

use super::super::{attr_chunk_tokens, salt_binding_value};

impl super::super::Codegen {
    pub(crate) fn render_attribute_runtime(
        &mut self,
        name: &str,
        chunks: &[AttrChunk],
    ) -> TokenStream2 {
        let chunks_tokens = chunks.iter().map(attr_chunk_tokens);
        quote! {
            ::insular::codegen::render_attribute(#name, &[#(#chunks_tokens),*], props, locals)
        }
    }

    pub(crate) fn render_salt_attribute_runtime(&self, binding: &SaltBinding) -> TokenStream2 {
        let name = format!("data-insular-salt-{}", binding.event);
        let value = salt_binding_value(binding);
        quote! {
            Some(::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#name))
                .value(::std::borrow::Cow::Borrowed(#value)))
        }
    }

    pub(crate) fn render_mrk_node(&self, node: &MrkNode) -> TokenStream2 {
        match node {
            MrkNode::Text(text) => match text {
                ::std::borrow::Cow::Borrowed(s) => {
                    quote! { ::std::vec::Vec::from([::insular::Node::Text(::std::borrow::Cow::Borrowed(#s))]) }
                }
                ::std::borrow::Cow::Owned(s) => {
                    quote! { ::std::vec::Vec::from([::insular::Node::Text(::std::borrow::Cow::Owned(#s.clone()))]) }
                }
            },
            MrkNode::Raw(raw) => match raw {
                ::std::borrow::Cow::Borrowed(s) => {
                    quote! { ::std::vec::Vec::from([::insular::Node::Raw(::std::borrow::Cow::Borrowed(#s))]) }
                }
                ::std::borrow::Cow::Owned(s) => {
                    quote! { ::std::vec::Vec::from([::insular::Node::Raw(::std::borrow::Cow::Owned(#s.clone()))]) }
                }
            },
            MrkNode::Element(el) => {
                let name = el.name.as_ref();
                let attrs: ::std::vec::Vec<_> = el
                    .attributes
                    .iter()
                    .map(|a| self.render_mrk_attribute(a))
                    .collect();
                let children: ::std::vec::Vec<_> = el
                    .children
                    .iter()
                    .map(|c| self.render_mrk_node(c))
                    .collect();
                quote! {
                    ::std::vec::Vec::from([::insular::Node::Element(::insular::Element {
                        name: ::std::borrow::Cow::Borrowed(#name),
                        attributes: ::std::vec![#(#attrs),*],
                        children: {
                            let mut __c: ::std::vec::Vec<::insular::Node> = ::std::vec::Vec::new();
                            #(__c.extend(#children);)*
                            __c
                        },
                    })])
                }
            }
        }
    }

    fn render_mrk_attribute(&self, attr: &Attribute) -> TokenStream2 {
        let key = attr.key.as_ref();

        match &attr.attr {
            AttributeType::Bool => {
                quote! { ::insular::Attribute::new(::std::borrow::Cow::Borrowed(#key)) }
            }
            AttributeType::KeyValue(_, value) => {
                let value = value.as_ref();
                quote! {
                    ::insular::Attribute::new(::std::borrow::Cow::Borrowed(#key))
                        .value(::std::borrow::Cow::Borrowed(#value))
                }
            }
        }
    }
}
