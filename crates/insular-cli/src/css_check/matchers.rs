//! Color literal and color function matchers.

use super::keywords::COLOR_KEYWORDS;
use super::source::{is_word_byte, starts_with_ignore_ascii_case};

const NON_OKLCH_FUNCTIONS: &[&str] = &["rgb", "rgba", "hsl", "hsla", "oklab", "lch"];
const ALL_COLOR_FUNCTIONS: &[&str] = &["rgb", "rgba", "hsl", "hsla", "oklab", "lch", "oklch"];

/// Find a `#rgb` through `#rrggbbaa` literal.
pub(super) fn find_hex_color_literal(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();

    for index in 0..bytes.len() {
        if bytes[index] != b'#' {
            continue;
        }

        let mut end = index + 1;

        while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
            end += 1;
        }

        let digits = end - index - 1;
        let boundary = !bytes.get(end).is_some_and(|byte| is_word_byte(*byte));

        if (3..=8).contains(&digits) && boundary {
            return Some(index);
        }
    }

    None
}

/// Find a non-OKLCH color function call.
pub(super) fn find_non_oklch_color_function(text: &str) -> Option<usize> {
    find_color_function(text, NON_OKLCH_FUNCTIONS)
}

fn find_color_function(text: &str, names: &[&str]) -> Option<usize> {
    let bytes = text.as_bytes();

    for index in 0..bytes.len() {
        let boundary = index == 0 || !is_word_byte(bytes[index - 1]);

        if !boundary {
            continue;
        }

        for name in names {
            if !starts_with_ignore_ascii_case(bytes, index, name) {
                continue;
            }

            if bytes.get(index + name.len()) == Some(&b'(') {
                return Some(index);
            }
        }
    }

    None
}

/// Find an `oklch(` function call case-insensitively.
pub(super) fn find_oklch_function(text: &str) -> Option<usize> {
    text.as_bytes()
        .windows("oklch(".len())
        .position(|window| window.eq_ignore_ascii_case(b"oklch("))
}

pub(super) fn contains_color_function_or_hex(value: &str) -> bool {
    find_hex_color_literal(value).is_some()
        || find_color_function(value, ALL_COLOR_FUNCTIONS).is_some()
}

pub(super) fn contains_color_keyword(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        if !is_word_byte(bytes[index]) {
            index += 1;
            continue;
        }

        let start = index;

        while index < bytes.len() && is_word_byte(bytes[index]) {
            index += 1;
        }

        let word = text[start..index].to_ascii_lowercase();

        if COLOR_KEYWORDS.contains(&word.as_str()) {
            return true;
        }
    }

    false
}
