//! Recursive module generation for every directory and `.html` component under
//! the configured component root.

use std::path::Path;

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use crate::compile_error;

pub(crate) fn generate_module(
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
            push_directory_module(manifest_dir, root_dir, &path, &mut modules)?;
            continue;
        }

        if path.extension().and_then(|s| s.to_str()) == Some("html") {
            components.push(generate_component(manifest_dir, root_dir, &path)?);
        }
    }

    Ok(quote! {
        #(#modules)*
        #(#components)*
    })
}

fn push_directory_module(
    manifest_dir: &Path,
    root_dir: &Path,
    path: &Path,
    modules: &mut Vec<TokenStream2>,
) -> Result<(), TokenStream2> {
    let dir_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();

    if is_skipped_directory(dir_name) {
        return Ok(());
    }

    let module_name = module_name_for(path);
    let module_ident = Ident::new(&module_name, Span::call_site());
    let submodule = generate_module(manifest_dir, root_dir, path)?;
    modules.push(quote! {
        pub mod #module_ident {
            #submodule
        }
    });
    Ok(())
}

fn is_skipped_directory(dir_name: &str) -> bool {
    dir_name.starts_with('.') || dir_name == "tests" || dir_name == "dist"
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

    Ok(crate::codegen::generate_component(
        manifest_dir,
        root_dir,
        path,
        &analyzed,
    ))
}
