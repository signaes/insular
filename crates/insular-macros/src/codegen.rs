//! Code generation: turn an analyzed `insular` template AST into a
//! typed builder that constructs a static `mrk_components::Component`.
//!
//! The generated builder keeps as much structure as possible in the
//! static `Component` tree. Anything that needs runtime evaluation
//! (interpolation, directives, component calls, slots with fallbacks)
//! is lowered into a synthetic prop and a private helper method that
//! returns `PropType::Nodes` (or `PropType::String` for attributes).

use std::path::{Path, PathBuf};

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use insular_core::template::ast::Template;

mod lower;
mod runtime;
mod tokens;
mod util;

pub(crate) use tokens::*;
pub(crate) use util::*;

/// Generate the complete builder struct for one `.html` component.
pub fn generate_component(
    manifest_dir: &Path,
    root_dir: &Path,
    path: &Path,
    analyzed: &Template,
) -> Result<TokenStream2, String> {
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

    let setters = analyzed.props.iter().map(|name| {
        let method = safe_ident(name);
        quote! {
            pub fn #method(self, value: impl Into<::insular::Value>) -> Self {
                self.prop(#name, value)
            }
        }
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
        #[allow(dead_code)]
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
                Self::__component().render(&props).expect("component render")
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
    Ok(tokens)
}

/// Shared code generation state.
pub(crate) struct Codegen {
    /// Root directory of the component tree being compiled.
    pub(crate) root_dir: PathBuf,
    /// Path of the current `.html` file.
    pub(crate) current_file: PathBuf,
    /// Counter for synthetic helper names.
    pub(crate) synth_count: usize,
    /// Ordered list of synthetic helper keys to call from `nodes()`.
    pub(crate) synth_keys: Vec<String>,
    /// Generated helper functions emitted into the builder `impl`.
    pub(crate) helpers: Vec<TokenStream2>,
}

impl Codegen {
    /// Allocate a fresh synthetic helper key.
    pub(crate) fn fresh_synth(&mut self) -> String {
        let n = self.synth_count;
        self.synth_count += 1;
        let key = format!("__synth_{n}");
        self.synth_keys.push(key.clone());
        key
    }
}
