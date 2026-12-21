//! Lower element attributes into static or dynamic `WrappedAttribute` forms.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::AttrChunk;

use super::super::{attr_chunk_tokens, simple_path};

impl super::super::Codegen {
    pub(crate) fn lower_attribute(&mut self, name: &str, chunks: &[AttrChunk]) -> TokenStream2 {
        if chunks.is_empty() {
            return quote! {
                ::insular::mrk_components::WrappedAttribute::Static(
                    ::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#name))
                )
            };
        }

        if chunks.len() == 1 {
            match &chunks[0] {
                AttrChunk::Static(s) if s.is_empty() => {
                    return quote! {
                        ::insular::mrk_components::WrappedAttribute::Static(
                            ::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#name))
                        )
                    };
                }
                AttrChunk::Static(s) => {
                    return quote! {
                        ::insular::mrk_components::WrappedAttribute::Static(
                            ::insular::insular_core::value::Attribute::new(::std::borrow::Cow::Borrowed(#name))
                                .value(::std::borrow::Cow::Borrowed(#s))
                        )
                    };
                }
                AttrChunk::Expr(expr) => match simple_path(expr) {
                    Some((key, path)) if path.is_empty() => {
                        return quote! {
                            ::insular::mrk_components::WrappedAttribute::Dynamic(
                                ::std::borrow::Cow::Borrowed(#name),
                                ::insular::mrk_components::Expr::Prop(::std::borrow::Cow::Borrowed(#key))
                            )
                        };
                    }
                    Some((key, path)) => {
                        let path_tokens: Vec<_> = path
                            .iter()
                            .map(|p| quote! { ::std::borrow::Cow::Borrowed(#p) })
                            .collect();
                        return quote! {
                            ::insular::mrk_components::WrappedAttribute::Dynamic(
                                ::std::borrow::Cow::Borrowed(#name),
                                ::insular::mrk_components::Expr::Eval {
                                    key: ::std::borrow::Cow::Borrowed(#key),
                                    path: ::std::vec![#(#path_tokens),*],
                                }
                            )
                        };
                    }
                    None => {}
                },
            }
        }

        let key = self.fresh_synth();
        let key_ident = Ident::new(&key, Span::call_site());
        let chunks_tokens: ::std::vec::Vec<_> = chunks.iter().map(attr_chunk_tokens).collect();
        let helper = quote! {
            fn #key_ident(
                props: &::insular::Props,
                _slots: &::insular::Slots,
                locals: &::insular::Props,
            ) -> ::insular::mrk_components::PropType {
                match ::insular::codegen::render_attribute(#name, &[#(#chunks_tokens),*], props, locals) {
                    Some(attr) => {
                        let value: ::std::borrow::Cow<'static, str> = match attr.attr {
                            ::insular::AttributeType::KeyValue(value) => {
                                ::std::borrow::Cow::Owned(value.to_string())
                            }
                            ::insular::AttributeType::Bool => ::std::borrow::Cow::Borrowed(""),
                        };
                        ::insular::mrk_components::PropType::String(value)
                    }
                    None => ::insular::mrk_components::PropType::String(::std::borrow::Cow::Borrowed("")),
                }
            }
        };
        self.helpers.push(helper);
        quote! {
            ::insular::mrk_components::WrappedAttribute::Dynamic(
                ::std::borrow::Cow::Borrowed(#name),
                ::insular::mrk_components::Expr::Prop(::std::borrow::Cow::Borrowed(stringify!(#key_ident)))
            )
        }
    }
}
