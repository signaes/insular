//! JSON string parsing and escape decoding.

use crate::Value;

use super::super::JsonError;
use super::Parser;

impl Parser<'_> {
    pub(super) fn parse_string(&mut self) -> Result<Value, JsonError> {
        self.expect('"')?;

        let start = self.pos;
        let mut out = String::new();

        loop {
            let Some(ch) = self.peek() else {
                return Err(JsonError::UnexpectedEnd);
            };

            if ch == '"' {
                self.advance();
                break;
            }

            if ch == '\\' {
                self.advance();
                let escaped = self.peek().ok_or(JsonError::UnexpectedEnd)?;
                self.advance();

                match escaped {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let codepoint = self.parse_hex_escape()?;
                        let Ok(ch) = char::try_from(codepoint) else {
                            return Err(JsonError::InvalidUtf8 { position: start });
                        };
                        out.push(ch);
                    }
                    _ => {
                        return Err(JsonError::InvalidEscape {
                            position: self.pos - 1,
                        });
                    }
                }
            } else {
                self.advance();
                out.push(ch);
            }
        }

        Ok(Value::from(out))
    }

    fn parse_hex_escape(&mut self) -> Result<u32, JsonError> {
        let mut value = 0u32;

        for _ in 0..4 {
            let ch = self.peek().ok_or(JsonError::UnexpectedEnd)?;
            self.advance();

            let digit = ch.to_digit(16).ok_or(JsonError::InvalidEscape {
                position: self.pos - 1,
            })?;

            value = value * 16 + digit;
        }

        Ok(value)
    }
}
