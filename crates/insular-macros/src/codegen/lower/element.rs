//! Lower literal HTML elements and `<slot>` placeholders.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::template::ast::{AttrChunk, Element, SaltBinding};

use super::super::{has_dynamic_content, has_runtime_directives, salt_binding_value};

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

        if has_runtime_directives(el) || has_dynamic_content(el) {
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
        let salt_attrs: ::std::vec::Vec<_> = el
            .salt
            .iter()
            .map(|binding| self.lower_salt_attribute(binding))
            .collect();
        let children = self.lower_node_list(&el.children);

        quote! {
            ::insular::mrk_components::Expr::Wrap {
                name: ::std::borrow::Cow::Borrowed(#name),
                attrs: {
                    let mut __attrs: ::std::vec::Vec<::insular::mrk_components::WrappedAttribute> = ::std::vec::Vec::new();
                    #(__attrs.push(#attrs);)*
                    #(__attrs.push(#salt_attrs);)*
                    __attrs
                },
                body: ::std::vec![#(::std::boxed::Box::new(#children)),*],
            }
        }
    }

    pub(crate) fn lower_salt_attribute(&self, binding: &SaltBinding) -> TokenStream2 {
        let name = format!("data-insular-salt-{}", binding.event);
        let value = salt_binding_value(binding);
        quote! {
            ::insular::mrk_components::WrappedAttribute::Static(
                ::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#name))
                    .value(::std::borrow::Cow::Borrowed(#value))
            )
        }
    }
}
