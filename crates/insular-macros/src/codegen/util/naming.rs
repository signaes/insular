//! Identifier naming helpers for generated builders and props.

use proc_macro2::{Ident, Span};

/// Convert a kebab-case tag name into a PascalCase Rust identifier.
pub(crate) fn pascal_case(s: &str) -> String {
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

/// Produce a Rust identifier for a prop setter.
///
/// Non-identifier-shaped names are sanitized to ASCII identifier characters,
/// and Rust keywords are escaped as raw identifiers where the language allows
/// it (keywords such as `self` and `crate` cannot be raw and get a suffix).
pub(crate) fn safe_ident(name: &str) -> Ident {
    let normalized = sanitize_ident(&name.replace('-', "_"));

    if is_non_raw_keyword(&normalized) || normalized == "_" {
        return Ident::new(&format!("{normalized}_"), Span::call_site());
    }

    if is_keyword(&normalized) {
        return Ident::new_raw(&normalized, Span::call_site());
    }

    Ident::new(&normalized, Span::call_site())
}

fn sanitize_ident(s: &str) -> String {
    if s.is_empty() {
        return "prop_".to_string();
    }

    let mut out: String = s
        .chars()
        .map(|ch| {
            if ch == '_' || ch.is_ascii_alphanumeric() {
                ch
            } else {
                '_'
            }
        })
        .collect();

    if out.starts_with(|ch: char| ch.is_ascii_digit()) {
        out.insert(0, '_');
    }

    out
}

fn is_non_raw_keyword(s: &str) -> bool {
    matches!(s, "self" | "Self" | "super" | "crate")
}

fn is_keyword(s: &str) -> bool {
    is_non_raw_keyword(s)
        || matches!(
            s,
            "as" | "break"
                | "const"
                | "continue"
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
                | "static"
                | "struct"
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
                | "gen"
        )
}
