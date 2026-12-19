//! CSS declaration scanning for normal and custom properties.

use super::blocks::{find_at_rule_block_ranges, is_inside_ranges};
use super::references::scan_custom_name_limited;
use super::source::{CleanSource, is_ws};

/// A normal CSS declaration with page-context and position metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NormalDeclaration {
    /// Property name.
    pub(super) property: String,
    /// Trimmed value.
    pub(super) value: String,
    /// Whether the declaration sits inside an `@page` block.
    pub(super) in_page: bool,
    /// 1-based source line.
    pub(super) line: usize,
    /// 1-based source column.
    pub(super) column: usize,
}

#[derive(Clone, Copy)]
pub(super) enum DeclKind {
    Custom,
    Normal,
}

pub(super) struct RawDecl {
    pub(super) candidate: usize,
    pub(super) property_start: usize,
    pub(super) property: String,
    pub(super) value: String,
    pub(super) match_end: usize,
}

/// Parse normal declarations from a source string.
#[cfg(test)]
pub(super) fn parse_normal_declarations(source: &str) -> Vec<NormalDeclaration> {
    parse_normal_declarations_clean(&CleanSource::new(source))
}

/// Parse normal declarations from cleaned source.
pub(super) fn parse_normal_declarations_clean(clean: &CleanSource) -> Vec<NormalDeclaration> {
    let text = clean.text();
    let page_ranges = find_at_rule_block_ranges(text, "page");
    let mut declarations = Vec::new();

    for raw in scan_declarations(clean, DeclKind::Normal, text.len()) {
        if raw.property.starts_with("--") {
            continue;
        }

        let (line, column) = clean.line_col(raw.property_start);
        declarations.push(NormalDeclaration {
            property: raw.property,
            value: raw.value,
            in_page: is_inside_ranges(raw.candidate, &page_ranges),
            line,
            column,
        });
    }

    declarations
}

pub(super) fn scan_declarations(clean: &CleanSource, kind: DeclKind, limit: usize) -> Vec<RawDecl> {
    let text = clean.text();
    let bytes = text.as_bytes();
    let limit = limit.min(bytes.len());
    let mut declarations = Vec::new();
    let mut cursor = 0;

    while cursor < limit {
        let at_boundary = cursor == 0 || matches!(bytes[cursor - 1], b';' | b'{');

        if at_boundary && let Some(declaration) = parse_declaration_at(text, cursor, limit, kind) {
            let next = declaration.match_end;
            declarations.push(declaration);
            cursor = next;
            continue;
        }

        cursor += 1;
    }

    declarations
}

fn parse_declaration_at(text: &str, start: usize, limit: usize, kind: DeclKind) -> Option<RawDecl> {
    let bytes = text.as_bytes();
    let mut index = skip_ws_limited(bytes, start, limit);
    let property_start = index;

    index = match kind {
        DeclKind::Custom => scan_custom_name_limited(text, index, limit)?,
        DeclKind::Normal => scan_normal_name(bytes, index, limit)?,
    };

    let property = text[property_start..index].to_string();
    index = skip_ws_limited(bytes, index, limit);

    if index >= limit || bytes.get(index) != Some(&b':') {
        return None;
    }

    let value_start = index + 1;
    let mut value_end = value_start;

    while value_end < limit && !matches!(bytes[value_end], b';' | b'{' | b'}') {
        value_end += 1;
    }

    if value_end == value_start || value_end >= limit || bytes[value_end] == b'{' {
        return None;
    }

    let value = text[value_start..value_end].trim().to_string();
    let match_end = if bytes[value_end] == b';' {
        value_end + 1
    } else {
        value_end
    };

    Some(RawDecl {
        candidate: start,
        property_start,
        property,
        value,
        match_end,
    })
}

fn scan_normal_name(bytes: &[u8], start: usize, limit: usize) -> Option<usize> {
    let mut index = start;

    while index < limit && (bytes[index].is_ascii_alphabetic() || bytes[index] == b'-') {
        index += 1;
    }

    if index == start { None } else { Some(index) }
}

fn skip_ws_limited(bytes: &[u8], mut index: usize, limit: usize) -> usize {
    while index < limit && bytes.get(index).is_some_and(|byte| is_ws(*byte)) {
        index += 1;
    }

    index
}
