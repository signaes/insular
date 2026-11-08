//! Proc-macro for compiling insular `.html` components into typed Rust builders.
//!
//! See [`components!`] for usage.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod codegen;

use std::path::{Path, PathBuf};

use proc_macro::TokenStream;
use proc_macro2::{Ident, Span, TokenStream as TokenStream2, TokenTree};
use quote::quote;

use codegen::normalize_path;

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
    let manifest_dir = normalize_path(
        &std::env::var("CARGO_MANIFEST_DIR")
            .map(PathBuf::from)
            .expect("CARGO_MANIFEST_DIR must be set"),
    );
    let root = normalize_path(&manifest_dir.join(rel_path));

    if !root.exists() {
        return Err(compile_error(&format!(
            "component directory does not exist: {}",
            root.display()
        )));
    }

    let module = generate_module(&manifest_dir, &root, &root)?;

    let tokens = quote! {
        pub mod #module_name {
            #module
        }
    };

    if std::env::var("INSULAR_DEBUG").is_ok() {
        let out = manifest_dir.join("target").join("insular-debug.rs");
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&out, tokens.to_string());
    }

    Ok(tokens)
}

fn generate_module(
    manifest_dir: &Path,
    root_dir: &Path,
    dir: &Path,
) -> Result<TokenStream2, TokenStream2> {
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
            let dir_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if dir_name.starts_with('.') || dir_name == "tests" || dir_name == "dist" {
                continue;
            }
            let module_name = module_name_for(&path);
            let module_ident = Ident::new(&module_name, Span::call_site());
            let submodule = generate_module(manifest_dir, root_dir, &path)?;
            modules.push(quote! {
                pub mod #module_ident {
                    #submodule
                }
            });
        } else if path.extension().and_then(|s| s.to_str()) == Some("html") {
            components.push(generate_component(manifest_dir, root_dir, &path)?);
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

fn generate_component(
    manifest_dir: &Path,
    root_dir: &Path,
    path: &Path,
) -> Result<TokenStream2, TokenStream2> {
    let template = insular_core::Template::parse_file(path)
        .map_err(|err| compile_error(&format!("{}: {}", path.display(), err)))?;

    let analyzed: insular_core::template::ast::Template = template.into();

    codegen::generate_component(manifest_dir, root_dir, path, &analyzed)
        .map_err(|err| compile_error(&format!("{}: {}", path.display(), err)))
}
