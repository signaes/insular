//! Proc-macro for compiling insular `.html` components into typed Rust builders.
//!
//! See [`components!`] for usage.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use std::path::{Path, PathBuf};

use proc_macro::TokenStream;
use proc_macro2::{Ident, Span, TokenStream as TokenStream2, TokenTree};
use quote::quote;

/// Compile every `.html` file under a directory into a module of typed
/// component builders.
///
/// ```ignore
/// insular::components!("components" as ui);
///
/// let html = ui::Card::new()
///     .title("Hello")
///     .render();
/// ```
///
/// The path is relative to `CARGO_MANIFEST_DIR`. The module name (`ui` in the
/// example) is required.
#[proc_macro]
pub fn components(input: TokenStream) -> TokenStream {
    match parse_args(input) {
        Ok((path, name)) => match generate_components(&path, &name) {
            Ok(tokens) => tokens.into(),
            Err(err) => err.into(),
        },
        Err(err) => err.into(),
    }
}

fn compile_error(message: &str) -> TokenStream2 {
    quote! {
        compile_error!(#message);
    }
}

fn parse_args(input: TokenStream) -> Result<(String, Ident), TokenStream2> {
    let tokens: TokenStream2 = input.into();
    let mut iter = tokens.into_iter().peekable();

    let path = match iter.next() {
        Some(TokenTree::Literal(lit)) => {
            let s = lit.to_string();
            s.strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .map(ToString::to_string)
                .ok_or_else(|| compile_error("expected a quoted string path"))?
        }
        _ => {
            return Err(compile_error(
                "expected a string literal path, e.g. \"components\" as ui",
            ));
        }
    };

    match iter.next() {
        Some(TokenTree::Ident(ident)) if ident == "as" => {}
        _ => return Err(compile_error("expected `as` followed by a module name")),
    }

    let name = match iter.next() {
        Some(TokenTree::Ident(ident)) => ident,
        _ => return Err(compile_error("expected a module name after `as`")),
    };

    if iter.next().is_some() {
        return Err(compile_error("unexpected tokens after module name"));
    }

    Ok((path, name))
}

fn generate_components(rel_path: &str, module_name: &Ident) -> Result<TokenStream2, TokenStream2> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .expect("CARGO_MANIFEST_DIR must be set");
    let root = manifest_dir.join(rel_path);

    if !root.exists() {
        return Err(compile_error(&format!(
            "component directory does not exist: {}",
            root.display()
        )));
    }

    let module = generate_module(&manifest_dir, &root)?;

    Ok(quote! {
        pub mod #module_name {
            #module
        }
    })
}

fn generate_module(manifest_dir: &Path, dir: &Path) -> Result<TokenStream2, TokenStream2> {
    let mut entries = std::fs::read_dir(dir)
        .map_err(|err| compile_error(&format!("{err}")))?
        .filter_map(|entry| entry.ok())
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.path());

    let mut modules = Vec::new();
    let mut components = Vec::new();

    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            let module_name = module_name_for(&path);
            let module_ident = Ident::new(&module_name, Span::call_site());
            let submodule = generate_module(manifest_dir, &path)?;
            modules.push(quote! {
                pub mod #module_ident {
                    #submodule
                }
            });
        } else if path.extension().and_then(|s| s.to_str()) == Some("html") {
            components.push(generate_component(manifest_dir, &path)?);
        }
    }

    Ok(quote! {
        #(#modules)*
        #(#components)*
    })
}

fn module_name_for(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.replace('-', "_"))
        .unwrap_or_default()
}

fn generate_component(manifest_dir: &Path, path: &Path) -> Result<TokenStream2, TokenStream2> {
    let template = insular_core::Template::parse_file(path)
        .map_err(|err| compile_error(&format!("{}: {}", path.display(), err)))?;

    let tag = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("component");
    let struct_name = pascal_case(tag);
    let struct_ident = Ident::new(&struct_name, Span::call_site());

    let analyzed: insular_core::template::ast::Template = template.into();
    let prop_names = analyzed.props.clone();
    let setters = prop_names.iter().map(|name| {
        let method = safe_ident(name);
        quote! {
            pub fn #method(self, value: impl Into<insular::Value>) -> Self {
                self.prop(#name, value)
            }
        }
    });

    let relative = path.strip_prefix(manifest_dir).unwrap_or(path);
    let path_str = relative.to_string_lossy();

    Ok(quote! {
        #[allow(dead_code)]
        pub struct #struct_ident {
            props: insular::Props,
            slots: insular::Slots,
        }

        impl #struct_ident {
            const __SOURCE: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", #path_str));
            const __PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/", #path_str);

            pub fn new() -> Self {
                Self {
                    props: insular::Props::new(),
                    slots: insular::Slots {
                        default: Vec::new(),
                        named: std::collections::BTreeMap::new(),
                    },
                }
            }

            #[doc(hidden)]
            pub fn from_parts(props: insular::Props, slots: insular::Slots) -> Self {
                Self { props, slots }
            }

            pub fn prop(mut self, name: impl Into<std::string::String>, value: impl Into<insular::Value>) -> Self {
                self.props.insert(name.into(), value.into());
                self
            }

            #(#setters)*

            pub fn child(mut self, node: impl Into<insular::Node>) -> Self {
                self.slots.default.push(node.into());
                self
            }

            pub fn children<I, N>(mut self, nodes: I) -> Self
            where
                I: IntoIterator<Item = N>,
                N: Into<insular::Node>,
            {
                self.slots.default.extend(nodes.into_iter().map(Into::into));
                self
            }

            pub fn slot<I, N>(mut self, name: impl Into<std::string::String>, nodes: I) -> Self
            where
                I: IntoIterator<Item = N>,
                N: Into<insular::Node>,
            {
                let name = name.into();
                self.slots
                    .named
                    .entry(name)
                    .or_default()
                    .extend(nodes.into_iter().map(Into::into));
                self
            }

            fn __template() -> insular::Template {
                let origin = std::path::Path::new(Self::__PATH);
                insular::Template::parse(Self::__SOURCE, origin)
                    .expect("embedded component source is valid")
            }

            pub fn nodes(&self) -> Vec<insular::Node> {
                Self::__template().nodes(&self.props, &self.slots)
            }

            pub fn render(&self) -> String {
                Self::__template().render(&self.props, &self.slots)
            }
        }

        impl Default for #struct_ident {
            fn default() -> Self {
                Self::new()
            }
        }

        impl insular::Renderable for #struct_ident {
            fn render(&self) -> String {
                Self::__template().render(&self.props, &self.slots)
            }
        }

        impl From<#struct_ident> for Vec<insular::Node> {
            fn from(component: #struct_ident) -> Self {
                component.nodes()
            }
        }

        impl From<&#struct_ident> for Vec<insular::Node> {
            fn from(component: &#struct_ident) -> Self {
                component.nodes()
            }
        }
    })
}

fn pascal_case(s: &str) -> String {
    s.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn safe_ident(name: &str) -> Ident {
    let normalized = name.replace('-', "_");
    let rust_name = if is_valid_ident(&normalized) {
        normalized
    } else {
        format!("r#{normalized}")
    };
    Ident::new(&rust_name, Span::call_site())
}

fn is_valid_ident(s: &str) -> bool {
    !matches!(
        s,
        "as" | "break"
            | "const"
            | "continue"
            | "crate"
            | "else"
            | "enum"
            | "extern"
            | "false"
            | "fn"
            | "for"
            | "if"
            | "impl"
            | "in"
            | "let"
            | "loop"
            | "match"
            | "mod"
            | "move"
            | "mut"
            | "pub"
            | "ref"
            | "return"
            | "self"
            | "Self"
            | "static"
            | "struct"
            | "super"
            | "trait"
            | "true"
            | "type"
            | "unsafe"
            | "use"
            | "where"
            | "while"
            | "async"
            | "await"
            | "dyn"
            | "abstract"
            | "become"
            | "box"
            | "do"
            | "final"
            | "macro"
            | "override"
            | "priv"
            | "typeof"
            | "unsized"
            | "virtual"
            | "yield"
            | "try"
    )
}
