//! Runtime code generation for component invocations.

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::{AttrChunk, BuiltinComponent, ComponentCall};

use super::super::{attr_chunk_tokens, component_path, expr_tokens};

impl super::super::Codegen {
    pub(crate) fn component_helper(&mut self, key: &str, call: &ComponentCall) -> TokenStream2 {
        if call.def.builtin == Some(BuiltinComponent::Motion) {
            return self.motion_component_helper(key, call);
        }

        let key_ident = Ident::new(key, Span::call_site());
        let path = component_path(&self.current_file, &self.root_dir, &call.def);
        let prop_inits = self.component_prop_inits(call);

        let default_slot_nodes = self.render_nodes_runtime(&call.default_slot);

        let named_slot_inits: ::std::vec::Vec<_> = call
            .named_slots
            .iter()
            .map(|(name, slot_nodes)| {
                let nodes = self.render_nodes_runtime(slot_nodes);
                quote! {
                    component_slots.named.insert(
                        #name.to_string(),
                        #nodes
                    );
                }
            })
            .collect();

        let forwarded = if call.forwarded.is_empty() {
            quote! {}
        } else {
            let attrs: ::std::vec::Vec<_> = call
                .forwarded
                .iter()
                .map(|a| self.render_attribute_runtime(&a.name, &a.value))
                .collect();
            quote! {
                ::insular::codegen::apply_forwarded(
                    &mut rendered,
                    &[#(#attrs),*],
                    props,
                    locals,
                );
            }
        };

        let tag = call.def.tag.clone();
        let scope_class_tokens = match &call.def.scope_class {
            Some(class) => quote! { ::std::option::Option::Some(#class) },
            None => quote! { ::std::option::Option::None },
        };

        let island = match &call.island {
            Some(name) => {
                let name = name.clone();
                quote! {
                    ::insular::codegen::apply_island(&mut rendered, #name, &component_props);
                }
            }
            None => quote! {},
        };

        quote! {
            fn #key_ident(
                props: &::insular::Props,
                slots: &::insular::Slots,
                locals: &::insular::Props,
            ) -> ::insular::mrk_components::PropType {
                let mut component_props = ::insular::Props::new();
                #(#prop_inits)*
                let mut component_slots = ::insular::Slots::default();
                component_slots.default = #default_slot_nodes;
                #(#named_slot_inits)*
                let mut rendered = #path::from_parts(component_props, component_slots).nodes();
                #forwarded
                ::insular::codegen::apply_component_stamp(&mut rendered, #tag, #scope_class_tokens);
                #island
                ::insular::mrk_components::PropType::Nodes(rendered)
            }
        }
    }

    fn motion_component_helper(&mut self, key: &str, call: &ComponentCall) -> TokenStream2 {
        let key_ident = Ident::new(key, Span::call_site());
        let prop_inits = self.component_prop_inits(call);
        let children = self.render_nodes_runtime(&call.default_slot);
        let forwarded: ::std::vec::Vec<_> = call
            .forwarded
            .iter()
            .map(|attribute| {
                let name = attribute.name.clone();
                let value = self.render_attribute_runtime(&attribute.name, &attribute.value);
                quote! { (#name, #value) }
            })
            .collect();

        quote! {
            fn #key_ident(
                props: &::insular::Props,
                slots: &::insular::Slots,
                locals: &::insular::Props,
            ) -> ::insular::mrk_components::PropType {
                let mut component_props = ::insular::Props::new();
                #(#prop_inits)*
                let __children: ::std::vec::Vec<::insular::Node> = #children;
                let __forwarded: ::std::vec::Vec<(&str, ::std::option::Option<::insular::Attribute>)> =
                    ::std::vec![#(#forwarded),*];
                let node = ::insular::insular_core::template::motion::render_element(
                    &component_props,
                    __children,
                    &__forwarded,
                );
                ::insular::mrk_components::PropType::Nodes(::std::vec::Vec::from([node]))
            }
        }
    }

    fn component_prop_inits(&mut self, call: &ComponentCall) -> Vec<TokenStream2> {
        call.props
            .iter()
            .map(|(name, chunks)| {
                let value_expr = if chunks.len() == 1 {
                    match &chunks[0] {
                        AttrChunk::Static(s) if s.is_empty() => {
                            quote! { ::insular::Value::Bool(true) }
                        }
                        AttrChunk::Static(s) => {
                            let s = s.clone();
                            quote! { ::insular::Value::from(#s) }
                        }
                        AttrChunk::Expr(expr) => {
                            let expr_tokens = expr_tokens(expr);
                            quote! { ::insular::codegen::eval_expr(&#expr_tokens, props, locals) }
                        }
                    }
                } else {
                    let chunks_tokens = chunks.iter().map(attr_chunk_tokens);
                    quote! {
                        {
                            let mut text = ::std::string::String::new();
                            #(text.push_str(&::insular::codegen::eval_expr(&#chunks_tokens, props, locals).to_text());)*
                            ::insular::Value::from(text)
                        }
                    }
                };
                quote! { component_props.insert(#name.to_string(), #value_expr); }
            })
            .collect()
    }
}
