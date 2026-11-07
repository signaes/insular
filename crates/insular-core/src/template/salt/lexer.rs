//! Salt lexer.

use crate::template::salt::token::Token;

/// A lexical error with a byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    /// Byte offset where the error occurred.
    pub offset: usize,

    /// Human-readable message.
    pub message: String,
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at offset {}", self.message, self.offset)
    }
}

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
            '\'' | '"' => Token::String(read_string(&mut chars, ch)?),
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

fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '-'
}

fn read_ident(chars: &mut std::iter::Peekable<std::str::CharIndices>, source: &str) -> String {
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

fn read_string(
    chars: &mut std::iter::Peekable<std::str::CharIndices>,
    quote: char,
) -> Result<String, LexError> {
    // Consume opening quote.
    let (start_offset, _) = chars.next().expect("read_string called without quote");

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_simple_binding() {
        let tokens = lex("@click.prevent-default[esc]").unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::At,
                Token::Ident("click".to_string()),
                Token::Dot,
                Token::Ident("prevent-default".to_string()),
                Token::LBracket,
                Token::Ident("esc".to_string()),
                Token::RBracket,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn lexes_action_call() {
        let tokens = lex("toggle('.menu', 'open')").unwrap();
        assert_eq!(
            tokens,
            vec![
                Token::Ident("toggle".to_string()),
                Token::LParen,
                Token::String(".menu".to_string()),
                Token::Comma,
                Token::String("open".to_string()),
                Token::RParen,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn reports_unterminated_string() {
        let err = lex("'open").unwrap_err();
        assert!(err.message.contains("unterminated"));
    }
}
