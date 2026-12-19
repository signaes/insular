//! Filesystem path normalization and component module path helpers.

use std::path::{Path, PathBuf};

use proc_macro2::{Ident, Span, TokenStream as TokenStream2};
use quote::quote;

use super::naming::pascal_case;

/// Normalize a path by resolving `.` and `..` segments lexically.
///
/// This does not touch the filesystem, so symlinks are preserved.
pub(crate) fn normalize_path(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();

    for component in path.components() {
        match component {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => {
                result.push(component.as_os_str());
            }
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if result.file_name().is_some() {
                    result.pop();
                }
            }
            std::path::Component::Normal(name) => result.push(name),
        }
    }
    result
}

/// Compute the Rust module path components for a component file relative to
/// the component root. Dash in directory names becomes underscore.
fn module_components(path: &Path, root_dir: &Path) -> Vec<String> {
    let path = normalize_path(path);
    let root_dir = normalize_path(root_dir);
    let relative = path.strip_prefix(&root_dir).unwrap_or(&path);
    relative
        .parent()
        .map(|p| {
            p.components()
                .filter_map(|c| c.as_os_str().to_str().map(|s| s.replace('-', "_")))
                .collect()
        })
        .unwrap_or_default()
}

/// Generate a path expression pointing from the current component file to the
/// builder struct for `def`.
pub(crate) fn component_path(
    current_file: &Path,
    root_dir: &Path,
    def: &insular_core::template::ast::ComponentDef,
) -> TokenStream2 {
    let current_file = normalize_path(current_file);
    let def_path = normalize_path(&def.path);
    let current_components = module_components(&current_file, root_dir);
    let def_components = module_components(&def_path, root_dir);

    let mut prefix_len = 0;

    while path_prefix_matches_at(&current_components, &def_components, prefix_len) {
        prefix_len += 1;
    }

    let supers = (prefix_len..current_components.len()).map(|_| quote! { super });
    let downs = def_components.iter().skip(prefix_len).map(|c| {
        let ident = Ident::new(c, Span::call_site());
        quote! { #ident }
    });
    let tag_stem = def_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&def.tag);
    let struct_name = pascal_case(tag_stem);
    let struct_ident = Ident::new(&struct_name, Span::call_site());

    quote! {
        #(#supers ::)* #(#downs ::)* #struct_ident
    }
}

fn path_prefix_matches_at(current: &[String], target: &[String], index: usize) -> bool {
    index < current.len() && index < target.len() && current[index] == target[index]
}
