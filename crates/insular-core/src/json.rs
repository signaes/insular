//! A zero-dependency JSON encoder and decoder for [`Value`].
//!
//! Output is compact and deterministic: object keys are emitted in sorted
//! order because [`Value::Map`] uses a [`BTreeMap`].

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::Value;

/// An error produced while parsing JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// The input ended before a value could be completed.
    UnexpectedEnd,

    /// An unexpected character was found.
    UnexpectedCharacter {
        /// Byte position of the offending character.
        position: usize,

        /// Human-readable description of what was expected.
        expected: String,
    },

    /// A numeric literal could not be parsed.
    InvalidNumber {
        /// Byte position where the number started.
        position: usize,
    },

    /// A string escape sequence is invalid or incomplete.
    InvalidEscape {
        /// Byte position where the escape started.
        position: usize,
    },

    /// A string contains an invalid UTF-8 sequence.
    InvalidUtf8 {
        /// Byte position where the invalid sequence started.
        position: usize,
    },
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JsonError::UnexpectedEnd => write!(f, "unexpected end of JSON input"),
            JsonError::UnexpectedCharacter { position, expected } => {
                write!(
                    f,
                    "unexpected character at byte {position}, expected {expected}"
                )
            }
            JsonError::InvalidNumber { position } => write!(f, "invalid number at byte {position}"),
            JsonError::InvalidEscape { position } => write!(f, "invalid escape at byte {position}"),
            JsonError::InvalidUtf8 { position } => write!(f, "invalid UTF-8 at byte {position}"),
        }
    }
}

impl std::error::Error for JsonError {}

/// Encode a [`Value`] as compact JSON.
pub fn encode(value: &Value) -> String {
    let mut out = String::new();
    encode_value(value, &mut out);
    out
}

fn encode_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(n) => write!(out, "{n}").unwrap(),
        Value::Float(f) => write!(out, "{f}").unwrap(),
        Value::Str(s) => encode_string(s, out),
        Value::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_value(item, out);
            }
            out.push(']');
        }
        Value::Map(map) => {
            out.push('{');
            for (i, (key, value)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_string(key, out);
                out.push(':');
                encode_value(value, out);
            }
            out.push('}');
        }
    }
}

fn encode_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                write!(out, "\\u{:04x}", ch as u32).unwrap();
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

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

        if self.input[self.pos..].starts_with(literal) && end <= self.input.len() {
            self.pos = end;
            Ok(value)
        } else {
            Err(JsonError::UnexpectedCharacter {
                position: self.pos,
                expected: literal.to_string(),
            })
        }
    }

    fn parse_string(&mut self) -> Result<Value, JsonError> {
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

    fn parse_number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;

        if self.peek() == Some('-') {
            self.advance();
        }

        let mut seen_digit = false;

        if self.peek() == Some('0') {
            self.advance();
            seen_digit = true;
        } else {
            while let Some(ch) = self.peek() {
                if ch.is_ascii_digit() {
                    self.advance();
                    seen_digit = true;
                } else {
                    break;
                }
            }
        }

        let mut is_float = false;

        if self.peek() == Some('.') {
            is_float = true;
            self.advance();

            let mut frac_digit = false;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_digit() {
                    self.advance();
                    frac_digit = true;
                } else {
                    break;
                }
            }

            if !frac_digit {
                return Err(JsonError::InvalidNumber { position: start });
            }
        }

        if let Some(ch) = self.peek() {
            if ch == 'e' || ch == 'E' {
                is_float = true;
                self.advance();

                if let Some(sign) = self.peek() {
                    if sign == '+' || sign == '-' {
                        self.advance();
                    }
                }

                let mut exp_digit = false;
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_digit() {
                        self.advance();
                        exp_digit = true;
                    } else {
                        break;
                    }
                }

                if !exp_digit {
                    return Err(JsonError::InvalidNumber { position: start });
                }
            }
        }

        if !seen_digit {
            return Err(JsonError::InvalidNumber { position: start });
        }

        let text = &self.input[start..self.pos];

        if is_float {
            text.parse::<f64>()
                .map(Value::Float)
                .map_err(|_| JsonError::InvalidNumber { position: start })
        } else {
            text.parse::<i64>()
                .map(Value::Int)
                .map_err(|_| JsonError::InvalidNumber { position: start })
        }
    }

    fn parse_array(&mut self) -> Result<Value, JsonError> {
        self.expect('[')?;
        self.skip_whitespace();

        let mut items = Vec::new();

        if self.peek() == Some(']') {
            self.advance();
            return Ok(Value::List(items));
        }

        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();

            match self.peek() {
                Some(',') => {
                    self.advance();
                    self.skip_whitespace();

                    if self.peek() == Some(']') {
                        return Err(JsonError::UnexpectedCharacter {
                            position: self.pos,
                            expected: "a value".to_string(),
                        });
                    }
                }
                Some(']') => {
                    self.advance();
                    return Ok(Value::List(items));
                }
                _ => {
                    return Err(JsonError::UnexpectedCharacter {
                        position: self.pos,
                        expected: "',' or ']'".to_string(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, JsonError> {
        self.expect('{')?;
        self.skip_whitespace();

        let mut map = BTreeMap::new();

        if self.peek() == Some('}') {
            self.advance();
            return Ok(Value::Map(map));
        }

        loop {
            self.skip_whitespace();
            let key = match self.parse_value()? {
                Value::Str(s) => s.into_owned(),
                _ => {
                    return Err(JsonError::UnexpectedCharacter {
                        position: self.pos,
                        expected: "a string key".to_string(),
                    });
                }
            };

            self.skip_whitespace();
            self.expect(':')?;

            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_whitespace();

            match self.peek() {
                Some(',') => {
                    self.advance();
                    self.skip_whitespace();

                    if self.peek() == Some('}') {
                        return Err(JsonError::UnexpectedCharacter {
                            position: self.pos,
                            expected: "a key".to_string(),
                        });
                    }
                }
                Some('}') => {
                    self.advance();
                    return Ok(Value::Map(map));
                }
                _ => {
                    return Err(JsonError::UnexpectedCharacter {
                        position: self.pos,
                        expected: "',' or '}'".to_string(),
                    });
                }
            }
        }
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
                expected: match expected {
                    '"' => "'\"'".to_string(),
                    '[' => "'['".to_string(),
                    ']' => "']'".to_string(),
                    '{' => "'{'".to_string(),
                    '}' => "'}'".to_string(),
                    ':' => "':'".to_string(),
                    _ => "a specific character".to_string(),
                },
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let value = Value::Map(BTreeMap::from([
            ("null".to_string(), Value::Null),
            ("bool".to_string(), Value::Bool(true)),
            ("int".to_string(), Value::Int(-42)),
            ("float".to_string(), Value::Float(1.5)),
            ("string".to_string(), Value::from("hello \"world\"")),
            (
                "list".to_string(),
                Value::List(vec![Value::Int(1), Value::Int(2)]),
            ),
        ]));

        let json = value.to_json();
        let decoded = Value::from_json(&json).unwrap();
        assert_eq!(value, decoded);
    }

    #[test]
    fn decode_object() {
        let value = Value::from_json(r#"{"name":"Ada","age":42}"#).unwrap();
        let map = value.get("name").unwrap();
        assert_eq!(map, &Value::from("Ada"));
    }

    #[test]
    fn decode_array() {
        let value = Value::from_json(r#"[1,2,3]"#).unwrap();
        assert_eq!(value.index(1), Some(&Value::Int(2)));
    }

    #[test]
    fn decode_string_escapes() {
        let value = Value::from_json(r#""hello\nworld""#).unwrap();
        assert_eq!(value, Value::from("hello\nworld"));
    }

    #[test]
    fn decode_rejects_trailing_garbage() {
        let err = Value::from_json(r#"42x"#).unwrap_err();
        assert!(matches!(err, JsonError::UnexpectedCharacter { .. }));
    }

    #[test]
    fn decode_rejects_unclosed_string() {
        let err = Value::from_json(r#""hello"#).unwrap_err();
        assert_eq!(err, JsonError::UnexpectedEnd);
    }

    #[test]
    fn decode_rejects_invalid_escape() {
        let err = Value::from_json(r#""\q""#).unwrap_err();
        assert!(matches!(err, JsonError::InvalidEscape { .. }));
    }

    #[test]
    fn encode_escapes_special_characters() {
        let value = Value::from("a\nb\tc\"d");
        assert_eq!(value.to_json(), r#""a\nb\tc\"d""#);
    }
}
