//! Raw length, time, and component numeric literal matchers.

use super::source::{is_word_byte, starts_with_ignore_ascii_case};

const RAW_UNITS: &[&str] = &[
    "rem", "px", "em", "ex", "ch", "vh", "vw", "vmin", "vmax", "cm", "mm", "in", "pt", "pc", "s",
    "ms",
];

pub(super) fn contains_raw_length_or_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        if match_length_or_time(bytes, index).is_some() {
            return true;
        }

        index += 1;
    }

    false
}

fn match_length_or_time(bytes: &[u8], start: usize) -> Option<usize> {
    let previous_ok = start == 0 || (!is_word_byte(bytes[start - 1]) && bytes[start - 1] != b'-');

    if !previous_ok {
        return None;
    }

    let number_start = if bytes[start] == b'-' {
        start + 1
    } else {
        start
    };
    let number_end = scan_number(bytes, number_start)?;
    let unit_start = number_end;

    for unit in RAW_UNITS {
        if !starts_with_ignore_ascii_case(bytes, unit_start, unit) {
            continue;
        }

        let after = unit_start + unit.len();
        let boundary = !bytes.get(after).is_some_and(|byte| is_word_byte(*byte));

        if boundary {
            return Some(after);
        }
    }

    None
}

fn scan_number(bytes: &[u8], start: usize) -> Option<usize> {
    let first = *bytes.get(start)?;

    if first.is_ascii_digit() {
        let mut index = start;

        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }

        if bytes.get(index) == Some(&b'.') {
            index += 1;

            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
        }

        return Some(index);
    }

    if first != b'.' || !bytes.get(start + 1).is_some_and(u8::is_ascii_digit) {
        return None;
    }

    let mut index = start + 1;

    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }

    Some(index)
}

pub(super) fn raw_numeric_literal_violations(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut violations = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        let Some(end) = match_raw_numeric(bytes, index) else {
            index += 1;
            continue;
        };

        let matched = &text[index..end];
        let number_end = scan_number(
            bytes,
            if bytes[index] == b'-' {
                index + 1
            } else {
                index
            },
        )
        .unwrap_or(end);
        let number = &text[index..number_end];
        let unit = text[number_end..end].to_ascii_lowercase();
        let allowed_zero = is_zero_number(number) && unit.is_empty();
        let allowed_unit = unit == "%" || unit == "deg";

        if !allowed_zero && !allowed_unit {
            violations.push(matched.to_string());
        }

        index = end;
    }

    violations
}

fn match_raw_numeric(bytes: &[u8], start: usize) -> Option<usize> {
    let number_start = if bytes[start] == b'-' {
        start + 1
    } else {
        start
    };
    let number_end = scan_number(bytes, number_start)?;
    let mut end = number_end;

    while bytes
        .get(end)
        .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'%')
    {
        end += 1;
    }

    Some(end)
}

fn is_zero_number(number: &str) -> bool {
    number
        .bytes()
        .all(|byte| byte == b'-' || byte == b'.' || byte == b'0')
        && number.bytes().any(|byte| byte == b'0')
}
