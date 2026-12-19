//! Lower text chunks into static or runtime `Expr` forms.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::TextChunk;

use super::super::{simple_path, text_chunk_tokens};

impl super::super::Codegen {
    pub(crate) fn lower_text(&mut self, chunks: &[TextChunk]) -> TokenStream2 {
        if chunks.is_empty() {
            return quote! {
                ::insular::mrk_components::Expr::List(::std::vec::Vec::new())
            };
        }

        if chunks.len() == 1 {
            match &chunks[0] {
                TextChunk::Static(s) => {
                    return quote! {
                        ::insular::mrk_components::Expr::Text(::std::borrow::Cow::Borrowed(#s))
                    };
                }
                TextChunk::Expr(expr) => match simple_path(expr) {
                    Some((key, path)) if path.is_empty() => {
                        return quote! {
                            ::insular::mrk_components::Expr::Prop(::std::borrow::Cow::Borrowed(#key))
                        };
                    }
                    Some((key, path)) => {
                        let path_tokens: Vec<_> = path
                            .iter()
                            .map(|p| quote! { ::std::borrow::Cow::Borrowed(#p) })
                            .collect();
                        return quote! {
                            ::insular::mrk_components::Expr::Eval {
                                key: ::std::borrow::Cow::Borrowed(#key),
                                path: ::std::vec![#(#path_tokens),*],
                            }
                        };
                    }
                    None => {}
                },
            }
        }

        let key = self.fresh_synth();
        let key_ident = Ident::new(&key, Span::call_site());
        let chunks_tokens: ::std::vec::Vec<_> = chunks.iter().map(text_chunk_tokens).collect();
        let helper = quote! {
            fn #key_ident(
                props: &::insular::Props,
                _slots: &::insular::Slots,
                locals: &::insular::Props,
            ) -> ::insular::mrk_components::PropType {
                let merged = ::insular::codegen::render_text_string(
                    &[#(#chunks_tokens),*],
                    props,
                    locals,
                );
                ::insular::mrk_components::PropType::Nodes(::std::vec![::insular::insular_core::value::Node::Text(
                    ::std::borrow::Cow::Owned(merged)
                )])
            }
        };
        self.helpers.push(helper);
        quote! {
            ::insular::mrk_components::Expr::Eval {
                key: ::std::borrow::Cow::Borrowed(stringify!(#key_ident)),
                path: ::std::vec::Vec::new(),
            }
        }
    }
}
