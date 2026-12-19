//! JSON number parsing.

use crate::Value;

use super::super::JsonError;
use super::Parser;

impl Parser<'_> {
    pub(super) fn parse_number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;

        if self.peek() == Some('-') {
            self.advance();
        }

        let seen_digit = if self.peek() == Some('0') {
            self.advance();
            true
        } else {
            self.consume_digits()
        };

        let has_fraction = self.consume_fraction(start)?;
        let has_exponent = self.consume_exponent(start)?;
        let is_float = has_fraction || has_exponent;

        if !seen_digit {
            return Err(JsonError::InvalidNumber { position: start });
        }

        let text = &self.input[start..self.pos];

        if is_float {
            text.parse::<f64>()
                .ok()
                .map(Value::Float)
                .ok_or(JsonError::InvalidNumber { position: start })
        } else {
            text.parse::<i64>()
                .map(Value::Int)
                .map_err(|_| JsonError::InvalidNumber { position: start })
        }
    }

    fn consume_digits(&mut self) -> bool {
        let mut consumed = false;

        while let Some(ch) = self.peek() {
            if !ch.is_ascii_digit() {
                break;
            }

            self.advance();
            consumed = true;
        }

        consumed
    }

    fn consume_fraction(&mut self, start: usize) -> Result<bool, JsonError> {
        if self.peek() != Some('.') {
            return Ok(false);
        }

        self.advance();

        if !self.consume_digits() {
            return Err(JsonError::InvalidNumber { position: start });
        }

        Ok(true)
    }

    fn consume_exponent(&mut self, start: usize) -> Result<bool, JsonError> {
        let Some(ch) = self.peek() else {
            return Ok(false);
        };

        if !is_exponent_marker(ch) {
            return Ok(false);
        }

        self.advance();
        self.consume_sign();

        if !self.consume_digits() {
            return Err(JsonError::InvalidNumber { position: start });
        }

        Ok(true)
    }

    fn consume_sign(&mut self) {
        if self.peek().is_some_and(is_sign) {
            self.advance();
        }
    }
}

fn is_exponent_marker(ch: char) -> bool {
    ch == 'e' || ch == 'E'
}

fn is_sign(ch: char) -> bool {
    ch == '+' || ch == '-'
}
