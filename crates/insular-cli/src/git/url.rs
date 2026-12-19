//! Percent-encoding helpers for git source query parameters.

pub(crate) fn url_encode(s: &str) -> String {
    let mut out = String::new();

    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

pub(super) fn url_decode(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();

    while let Some(c) = chars.next() {
        if c != '%' {
            match c {
                '+' => out.push(' '),
                _ => out.push(c),
            }
            continue;
        }

        let high = chars.next().and_then(|h| h.to_digit(16));
        let low = chars.next().and_then(|l| l.to_digit(16));

        match (high, low) {
            (Some(high), Some(low)) => out.push(((high << 4) | low) as u8 as char),
            _ => out.push('%'),
        }
    }

    out
}
