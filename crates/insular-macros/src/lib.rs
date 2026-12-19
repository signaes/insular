//! Proc-macro for compiling insular `.html` components into typed Rust builders.
//!
//! See [`components!`] for usage.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

mod args;
mod codegen;
mod generator;
mod module;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

use args::parse_args;
use generator::generate_components;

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
    expand(input.into()).into()
}

pub(crate) fn expand(input: TokenStream2) -> TokenStream2 {
    let parsed = parse_args(input);

    match parsed {
        Ok((path, name)) => match generate_components(&path, &name) {
            Ok(tokens) => tokens,
            Err(err) => err,
        },
        Err(err) => err,
    }
}

fn compile_error(message: &str) -> TokenStream2 {
    quote! { compile_error!(#message); }
}
