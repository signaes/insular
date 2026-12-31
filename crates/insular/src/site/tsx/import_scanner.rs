//! Lexical scanner for ESM import specifiers in lowered JavaScript.
//!
//! The scanner walks source bytes instead of matching marker substrings, so
//! comments, string literals, template literals and regex literals never get
//! rewritten as imports.

/// Rewrite module specifiers in `code`, skipping literals and comments.
///
/// `replace` receives the raw specifier text between the quotes and returns a
/// replacement when the specifier resolves. Only side-effect `import "…"`
/// declarations and `from "…"`/`'…'` specifiers of real declarations are
/// visited; unmatched specifiers and malformed literals stay unchanged.
pub(super) fn rewrite_module_specifiers(
    code: &str,
    mut replace: impl FnMut(&str) -> Option<String>,
) -> String {
    let bytes = code.as_bytes();
    let mut output = String::with_capacity(code.len() + 32);
    let mut index = 0usize;
    let mut can_start_regex = true;

    while index < bytes.len() {
        let byte = bytes[index];

        if matches!(byte, b'"' | b'\'' | b'`') {
            let end = skip_literal(bytes, index);
            output.push_str(&code[index..end]);
            index = end;
            can_start_regex = false;
            continue;
        }

        if byte == b'/' && matches!(bytes.get(index + 1), Some(b'/' | b'*')) {
            let end = skip_comment(bytes, index);
            output.push_str(&code[index..end]);
            index = end;
            continue;
        }

        if byte == b'/'
            && can_start_regex
            && let Some(end) = skip_regex(bytes, index)
        {
            output.push_str(&code[index..end]);
            index = end;
            can_start_regex = false;
            continue;
        }

        if byte == b'/' {
            output.push('/');
            index += 1;
            can_start_regex = true;
            continue;
        }

        if is_identifier_start(byte) {
            let (word, end) = identifier(bytes, index);
            let start = index;
            index = end;
            output.push_str(&code[start..index]);

            if word != b"import" && word != b"from" {
                can_start_regex = starts_expression(word);
                continue;
            }

            let literal_start = skip_trivia(bytes, index);
            let rewritten = rewrite_specifier(code, bytes, literal_start, &mut replace);

            if let Some((literal_start, end, replacement)) = rewritten {
                output.push_str(&code[index..literal_start]);
                let quote = bytes[literal_start] as char;
                output.push(quote);
                output.push_str(&replacement);
                output.push(quote);
                index = end;
            }

            can_start_regex = false;
            continue;
        }

        if is_identifier_part(byte) {
            let start = index;
            index += 1;
            while index < bytes.len() && is_identifier_part(bytes[index]) {
                index += 1;
            }
            output.push_str(&code[start..index]);
            can_start_regex = false;
            continue;
        }

        if byte.is_ascii_whitespace() {
            output.push(byte as char);
            index += 1;
            continue;
        }

        if matches!(byte, b'+' | b'-') && bytes.get(index + 1) == Some(&byte) {
            output.push(byte as char);
            output.push(byte as char);
            index += 2;
            can_start_regex = false;
            continue;
        }

        let character = code[index..].chars().next().unwrap_or('\0');
        output.push(character);
        index += character.len_utf8();
        can_start_regex = opens_regex(byte);
    }

    output
}

fn identifier(bytes: &[u8], start: usize) -> (&[u8], usize) {
    let mut index = start + 1;

    while index < bytes.len() && is_identifier_part(bytes[index]) {
        index += 1;
    }

    (&bytes[start..index], index)
}

fn rewrite_specifier(
    code: &str,
    bytes: &[u8],
    literal_start: usize,
    replace: &mut impl FnMut(&str) -> Option<String>,
) -> Option<(usize, usize, String)> {
    if !matches!(bytes.get(literal_start), Some(b'"' | b'\'')) {
        return None;
    }

    let (end, closed) = scan_literal(bytes, literal_start);

    if !closed {
        return None;
    }

    let specifier = &code[literal_start + 1..end - 1];
    let replacement = replace(specifier)?;

    Some((literal_start, end, replacement))
}

fn is_identifier_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

fn is_identifier_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn starts_expression(word: &[u8]) -> bool {
    matches!(
        word,
        b"return"
            | b"typeof"
            | b"case"
            | b"in"
            | b"of"
            | b"new"
            | b"delete"
            | b"void"
            | b"do"
            | b"else"
            | b"throw"
            | b"yield"
            | b"await"
            | b"instanceof"
    )
}

fn opens_regex(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b'['
            | b'{'
            | b','
            | b';'
            | b':'
            | b'='
            | b'?'
            | b'!'
            | b'&'
            | b'|'
            | b'*'
            | b'%'
            | b'^'
            | b'~'
            | b'+'
            | b'-'
            | b'<'
            | b'>'
    )
}

fn skip_trivia(bytes: &[u8], start: usize) -> usize {
    let mut index = start;

    loop {
        while bytes
            .get(index)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            index += 1;
        }

        let is_comment =
            bytes.get(index) == Some(&b'/') && matches!(bytes.get(index + 1), Some(b'/' | b'*'));

        if !is_comment {
            return index;
        }

        index = skip_comment(bytes, index);
    }
}

fn skip_literal(bytes: &[u8], start: usize) -> usize {
    scan_literal(bytes, start).0
}

fn scan_literal(bytes: &[u8], start: usize) -> (usize, bool) {
    let quote = bytes[start];
    let mut index = start + 1;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte == b'\\' {
            index = (index + 2).min(bytes.len());
            continue;
        }

        if quote == b'`' && byte == b'$' && bytes.get(index + 1) == Some(&b'{') {
            index = skip_template_expression(bytes, index + 2);
            continue;
        }

        if byte == quote {
            return (index + 1, true);
        }

        index += 1;
    }

    (bytes.len(), false)
}

fn skip_template_expression(bytes: &[u8], start: usize) -> usize {
    let mut index = start;
    let mut depth = 1usize;

    while index < bytes.len() {
        let byte = bytes[index];

        if matches!(byte, b'"' | b'\'' | b'`') {
            index = skip_literal(bytes, index);
            continue;
        }

        if byte == b'/' && matches!(bytes.get(index + 1), Some(b'/' | b'*')) {
            index = skip_comment(bytes, index);
            continue;
        }

        index += 1;

        if byte == b'{' {
            depth += 1;
            continue;
        }

        if byte == b'}' {
            depth -= 1;

            if depth == 0 {
                return index;
            }
        }
    }

    bytes.len()
}

fn skip_comment(bytes: &[u8], start: usize) -> usize {
    if bytes.get(start + 1) == Some(&b'*') {
        let mut index = start + 2;

        while index + 1 < bytes.len() {
            if bytes[index] == b'*' && bytes[index + 1] == b'/' {
                return index + 2;
            }

            index += 1;
        }

        return bytes.len();
    }

    let mut index = start + 2;

    while index < bytes.len() && bytes[index] != b'\n' {
        index += 1;
    }

    index
}

fn skip_regex(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start + 1;
    let mut in_class = false;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte == b'\n' || byte == b'\r' {
            return None;
        }

        if byte == b'\\' {
            index += 2;
            continue;
        }

        if byte == b'[' && !in_class {
            in_class = true;
            index += 1;
            continue;
        }

        if byte == b']' && in_class {
            in_class = false;
            index += 1;
            continue;
        }

        if byte == b'/' && !in_class {
            index += 1;

            while index < bytes.len() && bytes[index].is_ascii_alphabetic() {
                index += 1;
            }

            return Some(index);
        }

        index += 1;
    }

    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
