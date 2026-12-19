//! Parsing of the `components!` macro input: a quoted path and module name.

use proc_macro2::{Ident, TokenStream as TokenStream2, TokenTree};

use crate::compile_error;

pub(crate) fn parse_args(input: TokenStream2) -> Result<(String, Ident), TokenStream2> {
    let mut iter = input.into_iter().peekable();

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
