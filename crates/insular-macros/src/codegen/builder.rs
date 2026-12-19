//! Generation of the public builder struct for one `.html` component.

use std::collections::BTreeSet;
use std::path::Path;

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::Template;

use super::{Codegen, pascal_case, safe_ident};

/// Methods and constants defined by the generated builder itself, which prop
/// setters must not shadow.
const RESERVED_SETTER_NAMES: &[&str] = &[
    "new",
    "from_parts",
    "prop",
    "child",
    "children",
    "slot",
    "__component",
    "nodes",
    "render",
    "__SOURCE",
    "__PATH",
];

/// Generate the complete builder struct for one `.html` component.
pub fn generate_component(
    manifest_dir: &Path,
    root_dir: &Path,
    path: &Path,
    analyzed: &Template,
) -> TokenStream2 {
    let tag = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("component");
    let struct_name = pascal_case(tag);
    let struct_ident = Ident::new(&struct_name, Span::call_site());

    let mut cx = Codegen {
        root_dir: root_dir.to_path_buf(),
        current_file: path.to_path_buf(),
        synth_count: 0,
        synth_keys: Vec::new(),
        helpers: Vec::new(),
    };

    let expr = cx.lower_nodes(&analyzed.roots);
    let helpers = cx.helpers;
    let synth_insertions = cx.synth_keys.iter().map(|key| {
        let key_ident = Ident::new(key, Span::call_site());
        quote! {
            props.insert(
                ::std::borrow::Cow::Borrowed(#key),
                Self::#key_ident(&self.props, &self.slots, &::insular::Props::new()),
            );
        }
    });

    let mut seen_setters: BTreeSet<String> = RESERVED_SETTER_NAMES
        .iter()
        .map(|name| (*name).to_string())
        .collect();
    let setters = analyzed.props.iter().filter_map(|name| {
        let method = safe_ident(name);

        if !seen_setters.insert(method.to_string()) {
            return None;
        }

        Some(quote! {
            pub fn #method(self, value: impl Into<::insular::Value>) -> Self {
                self.prop(#name, value)
            }
        })
    });

    let (source_include, path_expr) = if let Ok(relative) = path.strip_prefix(manifest_dir) {
        let path_str = relative.to_string_lossy();
        (
            quote! { include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", #path_str)) },
            quote! { concat!(env!("CARGO_MANIFEST_DIR"), "/", #path_str) },
        )
    } else {
        let abs_path = path.to_string_lossy();
        (quote! { include_str!(#abs_path) }, quote! { #abs_path })
    };

    let tokens = quote! {
        pub struct #struct_ident {
            props: ::insular::Props,
            slots: ::insular::Slots,
        }

        impl #struct_ident {
            const __SOURCE: &str = #source_include;
            const __PATH: &str = #path_expr;

            pub fn new() -> Self {
                Self {
                    props: ::insular::Props::new(),
                    slots: ::insular::Slots {
                        default: ::std::vec::Vec::new(),
                        named: ::std::collections::BTreeMap::new(),
                    },
                }
            }

            #[doc(hidden)]
            pub fn from_parts(props: ::insular::Props, slots: ::insular::Slots) -> Self {
                Self { props, slots }
            }

            pub fn prop(mut self, name: impl Into<::std::string::String>, value: impl Into<::insular::Value>) -> Self {
                self.props.insert(name.into(), value.into());
                self
            }

            #(#setters)*

            pub fn child(mut self, node: impl Into<::insular::Node>) -> Self {
                self.slots.default.push(node.into());
                self
            }

            pub fn children<I, N>(mut self, nodes: I) -> Self
            where
                I: IntoIterator<Item = N>,
                N: Into<::insular::Node>,
            {
                self.slots.default.extend(nodes.into_iter().map(Into::into));
                self
            }

            pub fn slot<I, N>(mut self, name: impl Into<::std::string::String>, nodes: I) -> Self
            where
                I: IntoIterator<Item = N>,
                N: Into<::insular::Node>,
            {
                let name = name.into();
                self.slots
                    .named
                    .entry(name)
                    .or_default()
                    .extend(nodes.into_iter().map(Into::into));
                self
            }

            fn __component() -> ::insular::mrk_components::Component {
                ::insular::mrk_components::Component {
                    name: ::std::borrow::Cow::Borrowed(#tag),
                    expr: #expr,
                }
            }

            #(#helpers)*

            pub fn nodes(&self) -> ::std::vec::Vec<::insular::Node> {
                let mut props = ::insular::mrk_components::Props::new();

                for (k, v) in &self.props {
                    props.insert(::std::borrow::Cow::Owned(k.clone()), ::insular::codegen::value_to_prop_type(v));
                }
                #(#synth_insertions)*

                if !self.slots.default.is_empty() {
                    props.insert(
                        ::std::borrow::Cow::Borrowed("__slot_default"),
                        ::insular::mrk_components::PropType::Nodes(
                            self.slots.default.clone()
                        ),
                    );
                }

                for (name, nodes) in &self.slots.named {
                    props.insert(
                        ::std::borrow::Cow::Owned(format!("__slot_{name}")),
                        ::insular::mrk_components::PropType::Nodes(nodes.clone()),
                    );
                }

                // Generated components render infallibly; a render error is an invariant violation.
                match Self::__component().render(&props) {
                    Ok(nodes) => nodes,
                    Err(err) => panic!("component render failed: {err}"),
                }
            }

            pub fn render(&self) -> ::std::string::String {
                self.nodes().iter().map(::insular::Renderable::render).collect()
            }
        }

        impl ::std::default::Default for #struct_ident {
            fn default() -> Self {
                Self::new()
            }
        }

        impl ::insular::Renderable for #struct_ident {
            fn render(&self) -> ::std::string::String {
                self.render()
            }
        }

        impl From<#struct_ident> for ::std::vec::Vec<::insular::Node> {
            fn from(component: #struct_ident) -> Self {
                component.nodes()
            }
        }

        impl From<&#struct_ident> for ::std::vec::Vec<::insular::Node> {
            fn from(component: &#struct_ident) -> Self {
                component.nodes()
            }
        }
    };
    tokens
}
