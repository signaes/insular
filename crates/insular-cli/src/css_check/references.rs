//! Custom property names, `var(--token)` references, and token swaps.

use std::collections::HashSet;

use super::source::{CleanSource, find_substring, skip_ws};
use super::tokens::CustomProperties;

/// A `var(--name` reference with its source position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct VarReference {
    /// Referenced token name.
    pub(super) name: String,
    /// 1-based source line.
    pub(super) line: usize,
    /// 1-based source column.
    pub(super) column: usize,
}

pub(super) fn scan_custom_name_limited(text: &str, start: usize, limit: usize) -> Option<usize> {
    let bytes = text.as_bytes();

    if start + 2 > limit || !text.get(start..)?.starts_with("--") {
        return None;
    }

    let mut index = start + 2;

    while index < limit && is_custom_name_byte(bytes[index]) {
        index += 1;
    }

    if index == start + 2 {
        None
    } else {
        Some(index)
    }
}

fn is_custom_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

/// Find every `var(--name` reference in cleaned source.
pub(super) fn find_var_references(clean: &CleanSource) -> Vec<VarReference> {
    let text = clean.text();
    let bytes = text.as_bytes();
    let mut references = Vec::new();
    let mut search = 0;

    while let Some(found) = find_substring(text, search, "var(") {
        let name_start = skip_ws(bytes, found + "var(".len());

        match scan_custom_name(text, name_start) {
            Some(name_end) => {
                let (line, column) = clean.line_col(found);
                references.push(VarReference {
                    name: text[name_start..name_end].to_string(),
                    line,
                    column,
                });
                search = name_end;
            }
            None => search = found + 1,
        }
    }

    references
}

fn scan_custom_name(text: &str, start: usize) -> Option<usize> {
    scan_custom_name_limited(text, start, text.len())
}

/// Match a value that is exactly `var(--name)` and return the token name.
pub(super) fn var_reference_name(value: &str) -> Option<&str> {
    let bytes = value.as_bytes();

    if !value.starts_with("var(") {
        return None;
    }

    let name_start = skip_ws(bytes, "var(".len());
    let name_end = scan_custom_name(value, name_start)?;
    let close = skip_ws(bytes, name_end);

    if bytes.get(close) != Some(&b')') || close + 1 != bytes.len() {
        return None;
    }

    Some(&value[name_start..name_end])
}

pub(super) fn resolve_token(name: &str, properties: &CustomProperties) -> Option<String> {
    let mut seen = HashSet::new();
    resolve_token_inner(name, properties, &mut seen)
}

fn resolve_token_inner(
    name: &str,
    properties: &CustomProperties,
    seen: &mut HashSet<String>,
) -> Option<String> {
    if !seen.insert(name.to_string()) {
        return None;
    }

    let value = properties.get(name)?;

    if let Some(reference) = var_reference_name(value) {
        return resolve_token_inner(reference, properties, seen);
    }

    Some(value.to_string())
}
