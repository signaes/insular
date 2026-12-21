//! Runtime code generation for the `:island` directive.

use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use insular_core::template::ast::Element;

impl super::super::Codegen {
    pub(crate) fn build_island_runtime(&mut self, el: &Element, island_name: &str) -> TokenStream2 {
        let name = el.name.as_str();
        let island_name = island_name.to_string();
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
                let mut nodes = ::std::vec::Vec::from([::insular::insular_core::value::Node::Element(::insular::insular_core::value::Element {
                    name: ::insular::insular_core::value::TagName::new(#name),
                    attributes: __attrs,
                    children: __children,
                })]);
                let mut island_props = ::insular::Props::new();

                for (k, v) in props.iter() {
                    island_props.insert(k.clone(), v.clone());
                }

                ::insular::codegen::apply_island(&mut nodes, #island_name, &island_props);
                nodes
            }
        }
    }
}
