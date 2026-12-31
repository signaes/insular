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

mod scanner;

#[cfg(test)]
use scanner::skip_literal;
use scanner::{Lexer, TokenKind};

/// Strip ESM `import` and `export` syntax so transpiled modules can be
/// concatenated into one browser bundle.
///
/// Handles both formatted and minified single-line modules: strings, template
/// literals, regex literals, comments and nested blocks are skipped so only
/// top-level module declarations are removed.
pub(crate) fn strip_module_borders(source: &str) -> String {
    let mut lexer = Lexer::new(source);
    let mut output = String::with_capacity(source.len());
    let mut depth = 0usize;
    let mut boundary = true;

    while let Some(token) = lexer.next_token() {
        let text = &source[token.start..token.end];

        match token.kind {
            TokenKind::OpenBrace => {
                depth += 1;
                output.push_str(text);
                boundary = false;
            }
            TokenKind::CloseBrace => {
                depth = depth.saturating_sub(1);
                output.push_str(text);
                boundary = depth == 0;
            }
            TokenKind::Semicolon if depth == 0 => {
                output.push(';');
                boundary = true;
            }
            TokenKind::Whitespace | TokenKind::Comment => {
                output.push_str(text);
            }
            TokenKind::Identifier if depth == 0 && boundary => {
                if text == "import" && is_import_statement(source, token.end) {
                    let end = skip_statement_end(source, token.start);
                    lexer.reset(end);
                    boundary = true;

                    continue;
                }

                if text == "export" {
                    let declaration_start = skip_inline_space(source, token.end);
                    let reexport =
                        matches!(source.as_bytes().get(declaration_start), Some(b'{' | b'*'));

                    if reexport {
                        let end = skip_statement_end(source, declaration_start);
                        lexer.reset(end);
                        boundary = true;
                    } else {
                        lexer.reset(declaration_start);
                        boundary = false;
                    }

                    continue;
                }

                output.push_str(text);
                boundary = false;
            }
            _ => {
                output.push_str(text);
                boundary = false;
            }
        }
    }

    output
}

fn is_import_statement(source: &str, after_keyword: usize) -> bool {
    !matches!(source.as_bytes().get(after_keyword), Some(b'(' | b'.'))
}

fn skip_inline_space(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut index = start;

    while matches!(bytes.get(index), Some(b' ' | b'\t' | b'\r')) {
        index += 1;
    }

    index
}

fn skip_statement_end(source: &str, start: usize) -> usize {
    let mut lexer = Lexer::new_at(source, start);

    while let Some(token) = lexer.next_token() {
        if token.kind == TokenKind::Semicolon {
            return token.end;
        }
    }

    source.len()
}

#[cfg(test)]
mod tests;
