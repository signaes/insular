//! CSS at-rule presence matchers used by the static checks.

use super::source::{find_substring, skip_ws};

/// Match `@media\s*\(\s*prefers-reduced-motion:\s*reduce\s*\)`.
pub(super) fn has_prefers_reduced_motion(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut search = 0;

    while let Some(found) = find_substring(text, search, "@media") {
        if matches_reduced_motion_at(bytes, found + "@media".len()) {
            return true;
        }

        search = found + 1;
    }

    false
}

fn matches_reduced_motion_at(bytes: &[u8], start: usize) -> bool {
    let text = std::str::from_utf8(bytes).unwrap_or("");
    let mut index = skip_ws(bytes, start);

    if bytes.get(index) != Some(&b'(') {
        return false;
    }

    index = skip_ws(bytes, index + 1);
    let marker = "prefers-reduced-motion:";

    if !text
        .get(index..)
        .is_some_and(|rest| rest.starts_with(marker))
    {
        return false;
    }

    index = skip_ws(bytes, index + marker.len());

    if !text
        .get(index..)
        .is_some_and(|rest| rest.starts_with("reduce"))
    {
        return false;
    }

    index = skip_ws(bytes, index + "reduce".len());
    bytes.get(index) == Some(&b')')
}

/// Match `@page\s*\{`.
pub(super) fn has_page_rule(text: &str) -> bool {
    has_at_rule_followed_by_brace(text, "@page")
}

/// Match `@media print\s*\{`.
pub(super) fn has_media_print_rule(text: &str) -> bool {
    has_at_rule_followed_by_brace(text, "@media print")
}

fn has_at_rule_followed_by_brace(text: &str, marker: &str) -> bool {
    let bytes = text.as_bytes();
    let mut search = 0;

    while let Some(found) = find_substring(text, search, marker) {
        let after = skip_ws(bytes, found + marker.len());

        if bytes.get(after) == Some(&b'{') {
            return true;
        }

        search = found + 1;
    }

    false
}

/// Split dark-theme CSS before `@media print`, matching the checker rule.
pub(super) fn before_print_media(text: &str) -> &str {
    match text.find("@media print") {
        Some(index) => &text[..index],
        None => text,
    }
}
