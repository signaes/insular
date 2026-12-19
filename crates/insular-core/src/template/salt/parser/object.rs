//! Salt object literal argument parsing.

use crate::template::salt::token::Token;

use super::{ParseError, Parser};

impl Parser<'_> {
    pub(super) fn object(&mut self) -> Result<String, ParseError> {
        self.expect(Token::LBrace)?;
        let mut parts = vec!["{".to_string()];
        self.push_object_entries(&mut parts)?;

        self.expect(Token::RBrace)?;
        parts.push("}".to_string());
        Ok(parts.join(""))
    }

    fn push_object_entries(&mut self, parts: &mut Vec<String>) -> Result<(), ParseError> {
        if self.peek() == Token::RBrace {
            return Ok(());
        }

        let mut first = true;

        loop {
            if !first {
                parts.push(",".to_string());
            }

            first = false;

            let key = self.expect_string("object key")?;
            parts.push(format!("\"{key}\""));
            self.expect(Token::Colon)?;
            parts.push(":".to_string());
            parts.push(self.object_value()?);

            if self.peek() != Token::Comma {
                return Ok(());
            }

            self.advance();
        }
    }

    fn object_value(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            Token::String(value) => {
                self.advance();
                Ok(format!("\"{value}\""))
            }
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            Token::LBrace => self.object(),
            Token::LBracket => {
                self.advance();
                let mut parts = vec!["[".to_string()];
                self.push_array_entries(&mut parts)?;
                self.expect(Token::RBracket)?;
                parts.push("]".to_string());
                Ok(parts.join(""))
            }
            token => Err(self.error(format!("unexpected token `{token:?}` in object value"))),
        }
    }

    fn push_array_entries(&mut self, parts: &mut Vec<String>) -> Result<(), ParseError> {
        if self.peek() == Token::RBracket {
            return Ok(());
        }

        let mut first = true;

        loop {
            if !first {
                parts.push(",".to_string());
            }

            first = false;
            parts.push(self.object_value()?);

            if self.peek() != Token::Comma {
                return Ok(());
            }

            self.advance();
        }
    }
}
