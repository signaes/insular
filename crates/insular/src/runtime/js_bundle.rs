//! Shared helpers for client bundle generation.

/// Stable 64-bit FNV-1a hasher.
///
/// Used by client bundle generators so bundle names stay identical across
/// Rust toolchain versions and builds stay byte-reproducible.
pub(crate) struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    pub(crate) fn new() -> Self {
        Self {
            state: Self::OFFSET_BASIS,
        }
    }

    pub(crate) fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(Self::PRIME);
        }
    }

    pub(crate) fn finish(&self) -> u64 {
        self.state
    }
}

/// Strip ESM `import` and `export` syntax so transpiled modules can be
/// concatenated into one browser bundle.
///
/// Handles both formatted and minified single-line modules: strings, template
/// literals, comments and nested blocks are skipped so only top-level module
/// declarations are removed.
pub(crate) fn strip_module_borders(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut output = String::with_capacity(source.len());
    let mut index = 0;
    let mut depth = 0usize;
    let mut boundary = true;

    while index < bytes.len() {
        let byte = bytes[index];

        if matches!(byte, b'"' | b'\'' | b'`') {
            let end = skip_literal(bytes, index);
            output.push_str(&source[index..end]);
            index = end;
            boundary = false;
            continue;
        }

        if byte == b'/' && matches!(bytes.get(index + 1), Some(b'/' | b'*')) {
            let end = skip_comment(bytes, index);
            output.push_str(&source[index..end]);
            index = end;
            continue;
        }

        if byte == b'{' {
            depth += 1;
            output.push('{');
            index += 1;
            boundary = false;
            continue;
        }

        if byte == b'}' {
            depth = depth.saturating_sub(1);
            output.push('}');
            index += 1;
            boundary = depth == 0;
            continue;
        }

        if byte == b';' && depth == 0 {
            output.push(';');
            index += 1;
            boundary = true;
            continue;
        }

        if byte.is_ascii_whitespace() {
            output.push(byte as char);
            index += 1;
            continue;
        }

        if depth == 0
            && boundary
            && starts_keyword(bytes, index, b"import")
            && is_import_statement(bytes, index + "import".len())
        {
            index = skip_statement(bytes, index);
            boundary = true;
            continue;
        }

        if depth == 0 && boundary && starts_keyword(bytes, index, b"export") {
            let after_keyword = index + "export".len();
            let declaration_start = skip_inline_space(bytes, after_keyword);
            let reexport = matches!(bytes.get(declaration_start), Some(b'{' | b'*'));

            if reexport {
                index = skip_statement(bytes, declaration_start);
                boundary = true;
            } else {
                index = declaration_start;
                boundary = false;
            }
            continue;
        }

        let character = source[index..].chars().next().unwrap_or('\0');
        output.push(character);
        index += character.len_utf8();
        boundary = false;
    }

    output
}

fn starts_keyword(bytes: &[u8], index: usize, keyword: &[u8]) -> bool {
    let Some(candidate) = bytes.get(index..index + keyword.len()) else {
        return false;
    };
    let next_is_identifier = bytes
        .get(index + keyword.len())
        .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'));

    candidate == keyword && !next_is_identifier
}

fn is_import_statement(bytes: &[u8], after_keyword: usize) -> bool {
    !matches!(bytes.get(after_keyword), Some(b'(' | b'.'))
}

fn skip_inline_space(bytes: &[u8], start: usize) -> usize {
    let mut index = start;

    while matches!(bytes.get(index), Some(b' ' | b'\t' | b'\r')) {
        index += 1;
    }

    index
}

fn skip_statement(bytes: &[u8], start: usize) -> usize {
    let mut index = start;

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

        if byte == b';' {
            break;
        }
    }

    index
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

fn skip_literal(bytes: &[u8], start: usize) -> usize {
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
            return index + 1;
        }

        index += 1;
    }

    bytes.len()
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

#[cfg(test)]
mod tests;
