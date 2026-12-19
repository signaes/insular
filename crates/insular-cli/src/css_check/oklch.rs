//! OKLCH literal parsing for contrast checks.

/// Parsed OKLCH components.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Oklch {
    /// Lightness in 0..1.
    pub(super) lightness: f64,
    /// Chroma.
    pub(super) chroma: f64,
    /// Hue angle in degrees.
    pub(super) hue: f64,
    /// Alpha in 0..1 (or whatever the literal says).
    pub(super) alpha: f64,
}

/// Parse an OKLCH literal using the checker's accepted syntax.
pub(super) fn parse_oklch(value: &str) -> Option<Oklch> {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();

    if bytes.len() < 7
        || !bytes[..6].eq_ignore_ascii_case(b"oklch(")
        || bytes[bytes.len() - 1] != b')'
    {
        return None;
    }

    let inner = &trimmed[6..trimmed.len() - 1];
    let (main, alpha_part) = match inner.split_once('/') {
        Some((main, alpha)) => (main, Some(alpha)),
        None => (inner, None),
    };

    let mut tokens = main.split_whitespace();
    let (Some(l_token), Some(c_token), Some(h_token), None) =
        (tokens.next(), tokens.next(), tokens.next(), tokens.next())
    else {
        return None;
    };

    let (l_digits, l_percent) = split_percent(l_token)?;
    let lightness_raw = parse_number_token(l_digits)?;
    let lightness = if l_percent {
        lightness_raw / 100.0
    } else {
        lightness_raw
    };
    let chroma = parse_number_token(c_token)?;
    let hue = parse_hue_token(h_token)?;
    let alpha = match alpha_part {
        None => 1.0,
        Some(part) => {
            let (digits, percent) = split_percent(part.trim())?;
            let raw = parse_number_token(digits)?;

            if percent { raw / 100.0 } else { raw }
        }
    };

    Some(Oklch {
        lightness,
        chroma,
        hue,
        alpha,
    })
}

fn split_percent(token: &str) -> Option<(&str, bool)> {
    match token.strip_suffix('%') {
        Some(number) if !number.is_empty() => Some((number, true)),
        Some(_) => None,
        None => Some((token, false)),
    }
}

fn parse_hue_token(token: &str) -> Option<f64> {
    let bytes = token.as_bytes();
    let digits = if bytes.len() > 3 && bytes[bytes.len() - 3..].eq_ignore_ascii_case(b"deg") {
        &token[..bytes.len() - 3]
    } else {
        token
    };
    parse_number_token(digits)
}

fn parse_number_token(token: &str) -> Option<f64> {
    if token.is_empty()
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
    {
        return None;
    }

    let mut parts = token.split('.');
    let integer = parts.next().unwrap_or("");
    let fraction = parts.next();

    if parts.next().is_some() {
        return None;
    }

    let digits = integer
        .bytes()
        .chain(fraction.unwrap_or("").bytes())
        .filter(|byte| byte.is_ascii_digit())
        .count();

    if digits == 0 {
        return None;
    }

    let mut normalized = String::new();

    if integer.is_empty() {
        normalized.push('0');
    } else {
        normalized.push_str(integer);
    }

    normalized.push('.');

    match fraction {
        Some(part) if !part.is_empty() => normalized.push_str(part),
        _ => normalized.push('0'),
    }

    normalized.parse::<f64>().ok()
}
