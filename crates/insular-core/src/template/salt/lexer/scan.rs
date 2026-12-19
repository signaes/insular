//! Salt identifier and string literal scanning helpers.

use super::error::LexError;

pub(super) fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '-'
}

pub(super) fn read_ident(
    chars: &mut std::iter::Peekable<std::str::CharIndices>,
    source: &str,
) -> String {
    let start = chars.peek().map(|(i, _)| *i).unwrap_or(0);

    while let Some((_offset, ch)) = chars.peek() {
        if is_ident_continue(*ch) {
            chars.next();
        } else {
            break;
        }
    }

    let end = chars.peek().map(|(i, _)| *i).unwrap_or(source.len());
    source[start..end].to_string()
}

pub(super) fn read_string(
    chars: &mut std::iter::Peekable<std::str::CharIndices>,
    quote: char,
    start_offset: usize,
) -> Result<String, LexError> {
    let mut value = String::new();

    while let Some((offset, ch)) = chars.next() {
        if ch == quote {
            return Ok(value);
        }

        if ch == '\\' {
            let Some((_, next)) = chars.next() else {
                return Err(LexError {
                    offset,
                    message: "unterminated string escape".to_string(),
                });
            };

            match next {
                'n' => value.push('\n'),
                't' => value.push('\t'),
                'r' => value.push('\r'),
                '\\' => value.push('\\'),
                q if q == quote => value.push(q),
                _ => value.push(next),
            }
            continue;
        }

        value.push(ch);
    }

    Err(LexError {
        offset: start_offset,
        message: "unterminated string literal".to_string(),
    })
}
