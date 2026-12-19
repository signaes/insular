//! Stripping `var()` calls and quoted strings before keyword checks.

pub(super) fn strip_vars_and_strings(value: &str) -> String {
    let without_vars = strip_var_calls(value);
    strip_quoted_segments(&without_vars)
}

fn strip_var_calls(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut index = 0;

    while index < value.len() {
        if value[index..].starts_with("var(")
            && let Some(close) = value[index + 4..].find(')')
        {
            index += 4 + close + 1;
            continue;
        }

        let ch = value[index..].chars().next().unwrap_or('\0');
        out.push(ch);
        index += ch.len_utf8();
    }

    out
}

fn strip_quoted_segments(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut index = 0;

    while index < bytes.len() {
        if matches!(bytes[index], b'"' | b'\'')
            && let Some(close) = find_quote(bytes, index + 1)
        {
            index = close + 1;
            continue;
        }

        let ch = value[index..].chars().next().unwrap_or('\0');
        out.push(ch);
        index += ch.len_utf8();
    }

    out
}

fn find_quote(bytes: &[u8], from: usize) -> Option<usize> {
    bytes
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, byte)| matches!(byte, b'"' | b'\''))
        .map(|(index, _)| index)
}
