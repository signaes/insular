//! Lower literal HTML elements and `<slot>` placeholders.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::template::ast::{AttrChunk, Element};

use super::super::needs_runtime_element;

impl super::super::Codegen {
    pub(crate) fn lower_element(&mut self, el: &Element) -> TokenStream2 {
        if el.name == "slot" {
            let name = el
                .attributes
                .iter()
                .find(|a| a.name == "name")
                .and_then(|a| match a.value.as_slice() {
                    [AttrChunk::Static(s)] => Some(s.clone()),
                    _ => None,
                });
            let fallback = self.lower_nodes(&el.children);
            let name_tokens = match &name {
                Some(n) => quote! { Some(::std::borrow::Cow::Borrowed(#n)) },
                None => quote! { None },
            };
            return quote! {
                ::insular::mrk_components::Expr::Slot {
                    name: #name_tokens,
                    fallback: ::std::boxed::Box::new(#fallback),
                }
            };
        }

        if needs_runtime_element(el) {
            let key = self.fresh_synth();
            let helper = self.element_helper(&key, el);
            self.helpers.push(helper);
            let key_ident = ::proc_macro2::Ident::new(&key, ::proc_macro2::Span::call_site());
            return quote! {
                ::insular::mrk_components::Expr::Eval {
                    key: ::std::borrow::Cow::Borrowed(stringify!(#key_ident)),
                    path: ::std::vec::Vec::new(),
                }
            };
        }

        let name = el.name.as_str();
        let attrs: ::std::vec::Vec<_> = el
            .attributes
            .iter()
            .map(|a| self.lower_attribute(&a.name, &a.value))
            .collect();
        let children = self.lower_node_list(&el.children);

        quote! {
            ::insular::mrk_components::Expr::Wrap {
                name: ::std::borrow::Cow::Borrowed(#name),
                attrs: {
                    let mut __attrs: ::std::vec::Vec<::insular::mrk_components::WrappedAttribute> = ::std::vec::Vec::new();
                    #(__attrs.push(#attrs);)*
                    __attrs
                },
                body: ::std::vec![#(::std::boxed::Box::new(#children)),*],
            }
        }
    }
}
