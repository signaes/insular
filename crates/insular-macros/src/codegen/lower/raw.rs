//! Lower pre-built `mrk` nodes that arrive through caller slots.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

impl super::super::Codegen {
    pub(crate) fn lower_raw_node(&mut self, raw: &insular_core::value::Node) -> TokenStream2 {
        match raw {
            insular_core::value::Node::Element(el) => {
                let name = el.name.as_ref();
                let attrs: ::std::vec::Vec<_> = el
                    .attributes
                    .iter()
                    .map(|a| self.lower_mrk_attribute(a))
                    .collect();
                let children: ::std::vec::Vec<_> =
                    el.children.iter().map(|c| self.lower_raw_node(c)).collect();
                quote! {
                    ::insular::mrk_components::Expr::Wrap {
                        name: ::std::borrow::Cow::Borrowed(#name),
                        attrs: ::std::vec![#(#attrs),*],
                        body: ::std::vec![#(::std::boxed::Box::new(#children)),*],
                    }
                }
            }
            insular_core::value::Node::Text(text) => {
                let text = text.as_ref();
                quote! {
                    ::insular::mrk_components::Expr::Text(::std::borrow::Cow::Borrowed(#text))
                }
            }
            insular_core::value::Node::Raw(raw) => {
                let raw = raw.as_ref();
                quote! {
                    ::insular::mrk_components::Expr::Raw(::std::borrow::Cow::Borrowed(#raw))
                }
            }
        }
    }

    pub(crate) fn lower_mrk_attribute(
        &mut self,
        attr: &insular_core::value::Attribute,
    ) -> TokenStream2 {
        match &attr.attr {
            insular_core::value::AttributeType::Bool => {
                let key = attr.key.as_ref();
                quote! {
                    ::insular::mrk_components::WrappedAttribute::Static(
                        ::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#key))
                    )
                }
            }
            insular_core::value::AttributeType::KeyValue(_, value) => {
                let key = attr.key.as_ref();
                let value = value.as_ref();
                quote! {
                    ::insular::mrk_components::WrappedAttribute::Static(
                        ::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#key))
                            .value(::std::borrow::Cow::Borrowed(#value))
                    )
                }
            }
        }
    }
}
