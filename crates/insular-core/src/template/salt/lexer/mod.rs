//! Salt lexer.

mod error;
mod scan;

#[cfg(test)]
mod tests;

use crate::template::salt::token::Token;

pub use self::error::LexError;
use self::scan::{is_ident_start, read_ident, read_string};

/// Lex a Salt source string into a token sequence terminated by `Eof`.
pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    let mut tokens = Vec::new();
    let mut chars = source.char_indices().peekable();

    while let Some((offset, ch)) = chars.peek() {
        let offset = *offset;
        let ch = *ch;
        let _ = offset;

        if ch.is_whitespace() {
            chars.next();
            continue;
        }

        let token = match ch {
            '@' => {
                chars.next();
                Token::At
            }
            '.' => {
                chars.next();
                Token::Dot
            }
            '[' => {
                chars.next();
                Token::LBracket
            }
            ']' => {
                chars.next();
                Token::RBracket
            }
            '(' => {
                chars.next();
                Token::LParen
            }
            ')' => {
                chars.next();
                Token::RParen
            }
            '{' => {
                chars.next();
                Token::LBrace
            }
            '}' => {
                chars.next();
                Token::RBrace
            }
            ',' => {
                chars.next();
                Token::Comma
            }
            ':' => {
                chars.next();
                Token::Colon
            }
            '\'' | '"' => {
                chars.next();
                Token::String(read_string(&mut chars, ch, offset)?)
            }
            _ if is_ident_start(ch) => Token::Ident(read_ident(&mut chars, source)),
            _ => {
                return Err(LexError {
                    offset,
                    message: format!("unexpected character `{ch}`"),
                });
            }
        };

        tokens.push(token);
    }

    tokens.push(Token::Eof);
    Ok(tokens)
}
