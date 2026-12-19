//! CSS and DESIGN.md hex-to-OKLCH conversion.

use super::ColorSpace;

pub(super) fn convert_css(source: &str, _space: ColorSpace) -> String {
    replace_hex(source, |matched| {
        hex_to_oklch(matched).map(|oklch| format!("{oklch} /* hex: {matched} */"))
    })
}

pub(super) fn convert_design_md(source: &str) -> String {
    let Some((start, end)) = insular::site::design::front_matter_range(source) else {
        return source.to_string();
    };

    let front = &source[start..end];
    let converted_front = replace_hex(front, |matched| {
        let hex = strip_optional_quotes(matched);

        hex_to_oklch(hex).map(|oklch| format!("{oklch} # hex: {hex}"))
    });

    format!("{}{}{}", &source[..start], converted_front, &source[end..])
}

fn replace_hex(source: &str, convert: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(source.len());
    let mut i = 0;

    while let Some(c) = source[i..].chars().next() {
        match match_hex(source, i) {
            Some((end, candidate)) => {
                match convert(candidate) {
                    Some(replacement) => out.push_str(&replacement),
                    None => out.push_str(candidate),
                }
                i = end;
            }
            None => {
                out.push(c);
                i += c.len_utf8();
            }
        }
    }

    out
}

fn match_hex(source: &str, start: usize) -> Option<(usize, &str)> {
    let bytes = source.as_bytes();
    let byte = *bytes.get(start)?;

    if byte == b'\'' || byte == b'"' {
        return match_quoted(source, start, byte);
    }

    if byte != b'#' {
        return None;
    }

    let mut end = start + 1;

    while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
        end += 1;
    }

    if end == start + 1 {
        return None;
    }

    if let Some(next) = source[end..].chars().next()
        && (next.is_alphanumeric() || next == '_')
    {
        return None;
    }

    Some((end, &source[start..end]))
}

fn match_quoted(source: &str, start: usize, quote: u8) -> Option<(usize, &str)> {
    let bytes = source.as_bytes();

    if bytes.get(start + 1) != Some(&b'#') {
        return None;
    }

    let rest = &source[start + 2..];
    let offset = rest.find(quote as char)?;
    let inner = &rest[..offset];
    let valid_length = matches!(inner.len(), 3 | 4 | 6 | 8);
    let all_hex = inner.bytes().all(|b| b.is_ascii_hexdigit());

    if !valid_length || !all_hex {
        return None;
    }

    let end = start + 2 + offset + 1;
    Some((end, &source[start..end]))
}

fn strip_optional_quotes(matched: &str) -> &str {
    let bytes = matched.as_bytes();
    let len = bytes.len();

    if len >= 2 && is_matching_quote(bytes[0] as char, bytes[len - 1] as char) {
        return &matched[1..len - 1];
    }
    matched
}

fn is_matching_quote(first: char, last: char) -> bool {
    matches!(first, '\'' | '"') && first == last
}

fn hex_to_oklch(hex: &str) -> Option<String> {
    let color = mrk_css::css::values::Color::hex(hex)?;
    let oklch = color.into_oklch().ok()?;
    Some(oklch.to_string())
}
