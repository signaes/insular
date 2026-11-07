//! Lexer for `insular` template expressions.

use crate::Value;
use crate::expr::token::Token;

/// An error produced by the expression lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LexError {
    /// An unexpected character was encountered.
    UnexpectedCharacter {
        /// Byte position of the character.
        position: usize,

        /// The offending character.
        character: char,
    },

    /// A string literal was not closed.
    UnterminatedString {
        /// Byte position where the string started.
        position: usize,
    },

    /// A string escape sequence is invalid.
    InvalidEscape {
        /// Byte position where the escape started.
        position: usize,
    },

    /// A numeric literal is invalid.
    InvalidNumber {
        /// Byte position where the number started.
        position: usize,
    },
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LexError::UnexpectedCharacter {
                position,
                character,
            } => {
                write!(f, "unexpected character {character:?} at byte {position}")
            }
            LexError::UnterminatedString { position } => {
                write!(f, "unterminated string starting at byte {position}")
            }
            LexError::InvalidEscape { position } => {
                write!(f, "invalid escape sequence at byte {position}")
            }
            LexError::InvalidNumber { position } => {
                write!(f, "invalid number at byte {position}")
            }
        }
    }
}

impl std::error::Error for LexError {}

/// Lex an expression string into a sequence of tokens.
pub fn lex(input: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(input).lex()
}

struct Lexer<'a> {
    input: &'a str,
    pos: usize,
    tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            tokens: Vec::new(),
        }
    }

    fn lex(mut self) -> Result<Vec<Token>, LexError> {
        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\n' | '\r' => self.advance(),
                '!' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        self.push(Token::Ne);
                    } else {
                        self.push(Token::Bang);
                    }
                }
                '|' => {
                    self.advance();
                    self.expect('|')?;
                    self.push(Token::Or);
                }
                '&' => {
                    self.advance();
                    self.expect('&')?;
                    self.push(Token::And);
                }
                '=' => {
                    self.advance();
                    self.expect('=')?;
                    self.push(Token::Eq);
                }
                '<' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        self.push(Token::Le);
                    } else {
                        self.push(Token::Lt);
                    }
                }
                '>' => {
                    self.advance();
                    if self.peek() == Some('=') {
                        self.advance();
                        self.push(Token::Ge);
                    } else {
                        self.push(Token::Gt);
                    }
                }
                '?' => {
                    self.advance();
                    self.expect('?')?;
                    self.push(Token::Coalesce);
                }
                '.' => {
                    self.advance();
                    self.push(Token::Dot);
                }
                '(' => {
                    self.advance();
                    self.push(Token::LParen);
                }
                ')' => {
                    self.advance();
                    self.push(Token::RParen);
                }
                '[' => {
                    self.advance();
                    self.push(Token::LBracket);
                }
                ']' => {
                    self.advance();
                    self.push(Token::RBracket);
                }
                ',' => {
                    self.advance();
                    self.push(Token::Comma);
                }
                '"' | '\'' => self.read_string(ch)?,
                '0'..='9' => self.read_number(),
                'a'..='z' | 'A'..='Z' | '_' => self.read_ident(),
                _ => {
                    return Err(LexError::UnexpectedCharacter {
                        position: self.pos,
                        character: ch,
                    });
                }
            }
        }

        self.push(Token::Eof);
        Ok(self.tokens)
    }

    fn read_string(&mut self, quote: char) -> Result<(), LexError> {
        let start = self.pos;
        self.advance();

        let mut out = String::new();

        loop {
            let Some(ch) = self.peek() else {
                return Err(LexError::UnterminatedString { position: start });
            };

            if ch == quote {
                self.advance();
                break;
            }

            if ch == '\\' {
                self.advance();
                let escaped = self
                    .peek()
                    .ok_or(LexError::UnterminatedString { position: start })?;
                self.advance();

                match escaped {
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    '\\' => out.push('\\'),
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    _ => return Err(LexError::InvalidEscape { position: start }),
                }
            } else {
                self.advance();
                out.push(ch);
            }
        }

        self.push(Token::String(out));
        Ok(())
    }

    fn read_number(&mut self) {
        let start = self.pos;

        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                self.advance();
            } else {
                break;
            }
        }

        let is_float = if self.peek() == Some('.') {
            let next_is_digit = self
                .input
                .get(self.pos + 1..)
                .and_then(|s| s.chars().next())
                .is_some_and(|ch| ch.is_ascii_digit());

            if next_is_digit {
                self.advance();
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_digit() {
                        self.advance();
                    } else {
                        break;
                    }
                }
                true
            } else {
                false
            }
        } else {
            false
        };

        let text = &self.input[start..self.pos];

        if is_float {
            self.push(Token::Number(Value::Float(text.parse().unwrap_or(0.0))));
        } else {
            self.push(Token::Number(Value::Int(text.parse().unwrap_or(0))));
        }
    }

    fn read_ident(&mut self) {
        let start = self.pos;

        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.advance();
            } else {
                break;
            }
        }

        let text = &self.input[start..self.pos];
        let token = match text {
            "true" => Token::True,
            "false" => Token::False,
            "null" => Token::Null,
            _ => Token::Ident(text.to_string()),
        };

        self.push(token);
    }

    fn expect(&mut self, expected: char) -> Result<(), LexError> {
        match self.peek() {
            Some(ch) if ch == expected => {
                self.advance();
                Ok(())
            }
            _ => Err(LexError::UnexpectedCharacter {
                position: self.pos,
                character: self.peek().unwrap_or('\0'),
            }),
        }
    }

    fn push(&mut self, token: Token) {
        self.tokens.push(token);
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn advance(&mut self) {
        if let Some(ch) = self.peek() {
            self.pos += ch.len_utf8();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexes_simple_expression() {
        let tokens = lex("user.name == 'Ada'").unwrap();
        assert_eq!(tokens[0], Token::Ident("user".to_string()));
        assert_eq!(tokens[1], Token::Dot);
        assert_eq!(tokens[2], Token::Ident("name".to_string()));
        assert_eq!(tokens[3], Token::Eq);
        assert_eq!(tokens[4], Token::String("Ada".to_string()));
        assert_eq!(tokens[5], Token::Eof);
    }

    #[test]
    fn lexes_operators() {
        let tokens = lex("a || b && c ?? d").unwrap();
        assert_eq!(tokens[1], Token::Or);
        assert_eq!(tokens[3], Token::And);
        assert_eq!(tokens[5], Token::Coalesce);
    }

    #[test]
    fn lexes_comparisons() {
        let tokens = lex("a == b != c < d <= e > f >= g").unwrap();
        assert_eq!(tokens[1], Token::Eq);
        assert_eq!(tokens[3], Token::Ne);
        assert_eq!(tokens[5], Token::Lt);
        assert_eq!(tokens[7], Token::Le);
        assert_eq!(tokens[9], Token::Gt);
        assert_eq!(tokens[11], Token::Ge);
    }

    #[test]
    fn lexes_numbers_and_literals() {
        let tokens = lex("true false null 42 1.5").unwrap();
        assert_eq!(tokens[0], Token::True);
        assert_eq!(tokens[1], Token::False);
        assert_eq!(tokens[2], Token::Null);
        assert_eq!(tokens[3], Token::Number(Value::Int(42)));
        assert_eq!(tokens[4], Token::Number(Value::Float(1.5)));
    }

    #[test]
    fn rejects_unterminated_string() {
        let err = lex("\"hi").unwrap_err();
        assert!(matches!(err, LexError::UnterminatedString { .. }));
    }

    #[test]
    fn lexes_brackets() {
        let tokens = lex("items[0]").unwrap();
        assert_eq!(tokens[0], Token::Ident("items".to_string()));
        assert_eq!(tokens[1], Token::LBracket);
        assert_eq!(tokens[2], Token::Number(Value::Int(0)));
        assert_eq!(tokens[3], Token::RBracket);
        assert_eq!(tokens[4], Token::Eof);
    }
}
