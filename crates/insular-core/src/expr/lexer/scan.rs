//! Scanning of string literals, numbers, and identifiers.

use crate::Value;
use crate::expr::token::Token;

use super::Lexer;
use super::error::LexError;

impl Lexer<'_> {
    pub(super) fn read_string(&mut self, quote: char) -> Result<(), LexError> {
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

    pub(super) fn read_number(&mut self) {
        let start = self.pos;

        self.advance_digits();

        let next_is_digit = self
            .input
            .get(self.pos + 1..)
            .and_then(|s| s.chars().next())
            .is_some_and(|ch| ch.is_ascii_digit());
        let is_float = self.peek() == Some('.') && next_is_digit;

        if is_float {
            self.advance();
            self.advance_digits();
        }

        let text = &self.input[start..self.pos];

        if is_float {
            self.push(Token::Number(Value::Float(text.parse().unwrap_or(0.0))));
        } else {
            self.push(Token::Number(Value::Int(text.parse().unwrap_or(0))));
        }
    }

    fn advance_digits(&mut self) {
        while let Some(ch) = self.peek() {
            if !ch.is_ascii_digit() {
                break;
            }

            self.advance();
        }
    }

    pub(super) fn read_ident(&mut self) {
        let start = self.pos;

        while let Some(ch) = self.peek() {
            if is_ident_continue(ch) {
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
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}
