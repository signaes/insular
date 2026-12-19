//! Scanning helpers for CSS `url(...)` arguments.

pub(super) fn find_url_case_insensitive(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();

    if bytes.len() < 4 {
        return None;
    }
    (0..bytes.len() - 3).find(|&j| matches_url_prefix(bytes, j))
}

fn matches_url_prefix(bytes: &[u8], index: usize) -> bool {
    bytes[index].eq_ignore_ascii_case(&b'u')
        && bytes[index + 1].eq_ignore_ascii_case(&b'r')
        && bytes[index + 2].eq_ignore_ascii_case(&b'l')
        && bytes[index + 3] == b'('
}

/// Parse the argument of a `url(` function and return the raw URL string
/// plus the number of bytes consumed from `s`, including the closing `)`.
pub(super) fn parse_url_argument(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0;

    while is_whitespace_at(bytes, i) {
        i += 1;
    }

    if i >= bytes.len() {
        return None;
    }

    let quote = if is_quote(bytes[i]) {
        let q = bytes[i];
        i += 1;
        Some(q)
    } else {
        None
    };

    let start = i;
    let url = match quote {
        Some(q) => scan_quoted_url(s, bytes, &mut i, q, start)?,
        None => scan_unquoted_url(s, bytes, &mut i, start),
    };

    while is_whitespace_at(bytes, i) {
        i += 1;
    }

    if !is_closing_paren_at(bytes, i) {
        return None;
    }
    i += 1; // closing paren

    Some((url, i))
}

fn scan_quoted_url(
    s: &str,
    bytes: &[u8],
    i: &mut usize,
    quote: u8,
    start: usize,
) -> Option<String> {
    while !reached_quote_or_end(bytes, *i, quote) {
        if is_escape_with_next(bytes, *i) {
            *i += 2;
        } else {
            *i += 1;
        }
    }

    if *i >= bytes.len() {
        return None;
    }

    let url = s[start..*i].to_string();
    *i += 1; // closing quote
    Some(url)
}

fn scan_unquoted_url(s: &str, bytes: &[u8], i: &mut usize, start: usize) -> String {
    while is_unquoted_url_byte(bytes, *i) {
        *i += 1;
    }
    s[start..*i].to_string()
}

fn is_whitespace_at(bytes: &[u8], index: usize) -> bool {
    bytes.get(index).is_some_and(u8::is_ascii_whitespace)
}

fn is_quote(byte: u8) -> bool {
    byte == b'\'' || byte == b'"'
}

fn is_closing_paren_at(bytes: &[u8], index: usize) -> bool {
    bytes.get(index) == Some(&b')')
}

fn reached_quote_or_end(bytes: &[u8], index: usize, quote: u8) -> bool {
    bytes.get(index).is_none_or(|&byte| byte == quote)
}

fn is_escape_with_next(bytes: &[u8], index: usize) -> bool {
    bytes.get(index) == Some(&b'\\') && index + 1 < bytes.len()
}

fn is_unquoted_url_byte(bytes: &[u8], index: usize) -> bool {
    bytes
        .get(index)
        .is_some_and(|&byte| byte != b')' && !byte.is_ascii_whitespace())
}
