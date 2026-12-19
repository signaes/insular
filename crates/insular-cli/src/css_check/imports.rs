//! `@import` rule parsing for gallery component stylesheets.

use super::source::{CleanSource, find_substring, is_ws, skip_ws};

/// An `@import` specifier with its source position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CssImport {
    /// Imported path.
    pub(super) specifier: String,
    /// 1-based source line.
    pub(super) line: usize,
    /// 1-based source column.
    pub(super) column: usize,
}

/// Parse `@import` rules from cleaned source.
pub(super) fn parse_imports(clean: &CleanSource) -> Vec<CssImport> {
    let text = clean.text();
    let mut imports = Vec::new();
    let mut search = 0;

    while let Some(found) = find_substring(text, search, "@import") {
        match parse_import_at(text, found) {
            Some((specifier, end)) => {
                let (line, column) = clean.line_col(found);
                imports.push(CssImport {
                    specifier,
                    line,
                    column,
                });
                search = end;
            }
            None => search = found + 1,
        }
    }

    imports
}

pub(super) fn parse_import_at(text: &str, start: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let after_name = start + "@import".len();
    let ws_end = skip_ws(bytes, after_name);

    if ws_end == after_name {
        return None;
    }

    if text
        .get(ws_end..)
        .is_some_and(|rest| rest.starts_with("url("))
        && let Some(found) = parse_import_tail(text, ws_end, true)
    {
        return Some(found);
    }

    parse_import_tail(text, ws_end, false)
}

pub(super) fn parse_import_tail(
    text: &str,
    mut index: usize,
    with_url: bool,
) -> Option<(String, usize)> {
    let bytes = text.as_bytes();

    if with_url {
        if !text
            .get(index..)
            .is_some_and(|rest| rest.starts_with("url("))
        {
            return None;
        }

        index = skip_ws(bytes, index + "url(".len());
    }

    if matches!(bytes.get(index), Some(b'\'') | Some(b'"')) {
        index += 1;
    }

    let capture_start = index;

    while index < bytes.len()
        && !matches!(bytes[index], b'"' | b'\'' | b')' | b';')
        && !is_ws(bytes[index])
    {
        index += 1;
    }

    if index == capture_start {
        return None;
    }

    let specifier = text[capture_start..index].to_string();

    if matches!(bytes.get(index), Some(b'\'') | Some(b'"')) {
        index += 1;
    }

    index = skip_ws(bytes, index);

    if bytes.get(index) == Some(&b')') {
        index += 1;
    }

    index = skip_ws(bytes, index);

    if bytes.get(index) != Some(&b';') {
        return None;
    }

    Some((specifier, index + 1))
}
