//! Top-level expansion of `components!`: resolve the component directory and
//! wrap the generated module in the requested module name.

use std::path::{Path, PathBuf};

use proc_macro2::{Ident, TokenStream as TokenStream2};
use quote::quote;

use crate::codegen::normalize_path;
use crate::compile_error;
use crate::module::generate_module;

pub(crate) fn generate_components(
    rel_path: &str,
    module_name: &Ident,
) -> Result<TokenStream2, TokenStream2> {
    let manifest_dir = manifest_dir_from_env(std::env::var("CARGO_MANIFEST_DIR"))?;
    let debug = std::env::var("INSULAR_DEBUG").is_ok();
    generate_components_in(&manifest_dir, rel_path, module_name, debug)
}

pub(crate) fn manifest_dir_from_env(
    value: Result<String, std::env::VarError>,
) -> Result<PathBuf, TokenStream2> {
    match value {
        Ok(dir) => Ok(normalize_path(Path::new(&dir))),
        Err(_) => Err(compile_error("CARGO_MANIFEST_DIR must be set")),
    }
}

pub(crate) fn generate_components_in(
    manifest_dir: &Path,
    rel_path: &str,
    module_name: &Ident,
    debug: bool,
) -> Result<TokenStream2, TokenStream2> {
    let manifest_dir = normalize_path(manifest_dir);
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

    if debug {
        write_debug_output(&manifest_dir, &tokens);
    }

    Ok(tokens)
}

fn write_debug_output(manifest_dir: &Path, tokens: &TokenStream2) {
    let out = manifest_dir.join("target").join("insular-debug.rs");

    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let _ = std::fs::write(&out, tokens.to_string());
}
