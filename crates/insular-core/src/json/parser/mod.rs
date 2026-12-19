//! Recursive-descent JSON parser core and cursor helpers.

mod compound;
mod number;
mod string;

use crate::Value;

use super::JsonError;

/// Decode a JSON string into a [`Value`].
pub fn decode(input: &str) -> Result<Value, JsonError> {
    let mut parser = Parser::new(input);
    let value = parser.parse_value()?;
    parser.skip_whitespace();

    if parser.pos < parser.input.len() {
        return Err(JsonError::UnexpectedCharacter {
            position: parser.pos,
            expected: "end of input".to_string(),
        });
    }

    Ok(value)
}

struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn parse_value(&mut self) -> Result<Value, JsonError> {
        self.skip_whitespace();

        let Some(ch) = self.peek() else {
            return Err(JsonError::UnexpectedEnd);
        };

        match ch {
            'n' => self.parse_literal("null", Value::Null),
            't' => self.parse_literal("true", Value::Bool(true)),
            'f' => self.parse_literal("false", Value::Bool(false)),
            '"' => self.parse_string(),
            '[' => self.parse_array(),
            '{' => self.parse_object(),
            '-' | '0'..='9' => self.parse_number(),
            _ => Err(JsonError::UnexpectedCharacter {
                position: self.pos,
                expected: "a JSON value".to_string(),
            }),
        }
    }

    fn parse_literal(&mut self, literal: &str, value: Value) -> Result<Value, JsonError> {
        let end = self.pos + literal.len();

        if self.matches_literal(literal, end) {
            self.pos = end;
            Ok(value)
        } else {
            Err(JsonError::UnexpectedCharacter {
                position: self.pos,
                expected: literal.to_string(),
            })
        }
    }

    fn matches_literal(&self, literal: &str, end: usize) -> bool {
        self.input[self.pos..].starts_with(literal) && end <= self.input.len()
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_ascii_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn expect(&mut self, expected: char) -> Result<(), JsonError> {
        match self.peek() {
            Some(ch) if ch == expected => {
                self.advance();
                Ok(())
            }
            _ => Err(JsonError::UnexpectedCharacter {
                position: self.pos,
                expected: format!("'{expected}'"),
            }),
        }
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
