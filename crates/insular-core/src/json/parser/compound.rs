//! JSON array and object parsing.

use std::collections::BTreeMap;

use crate::Value;

use super::super::JsonError;
use super::Parser;

impl Parser<'_> {
    pub(super) fn parse_array(&mut self) -> Result<Value, JsonError> {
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

    pub(super) fn parse_object(&mut self) -> Result<Value, JsonError> {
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
}
