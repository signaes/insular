//! Primary expressions: literals, arrays, objects, calls, and paths.

use std::collections::BTreeMap;

use crate::expr::ast::{Expr, PathSegment};
use crate::expr::token::Token;

use super::{ParseError, Parser};

impl Parser<'_> {
    pub(super) fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        match self.peek() {
            Token::True => {
                self.advance();
                Ok(Expr::Literal(crate::Value::Bool(true)))
            }
            Token::False => {
                self.advance();
                Ok(Expr::Literal(crate::Value::Bool(false)))
            }
            Token::Null => {
                self.advance();
                Ok(Expr::Literal(crate::Value::Null))
            }
            Token::String(s) => {
                let value = s.clone();
                self.advance();
                Ok(Expr::Literal(crate::Value::from(value)))
            }
            Token::Number(n) => {
                let value = n.clone();
                self.advance();
                Ok(Expr::Literal(value))
            }
            Token::Ident(name) => {
                let name = name.clone();
                self.advance();

                if self.peek() == &Token::LParen {
                    self.parse_call(name)
                } else {
                    self.parse_path_from_name(name)
                }
            }
            Token::LParen => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(Token::RParen)?;
                Ok(expr)
            }
            Token::LBracket => self.parse_array(),
            Token::LBrace => self.parse_object(),
            token => Err(ParseError::UnexpectedToken {
                token: token.clone(),
                expected: "a value or path".to_string(),
            }),
        }
    }

    fn parse_array(&mut self) -> Result<Expr, ParseError> {
        self.expect(Token::LBracket)?;
        let mut items = Vec::new();

        if self.peek() == &Token::RBracket {
            self.advance();
            return Ok(Expr::Array(items));
        }

        loop {
            items.push(self.parse_expr()?);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        self.expect(Token::RBracket)?;
        Ok(Expr::Array(items))
    }

    fn parse_object(&mut self) -> Result<Expr, ParseError> {
        self.expect(Token::LBrace)?;
        let mut entries = BTreeMap::new();

        if self.peek() == &Token::RBrace {
            self.advance();
            return Ok(Expr::Object(entries));
        }

        loop {
            let key = self.parse_object_key()?;
            self.expect(Token::Colon)?;
            let value = self.parse_expr()?;
            entries.insert(key, value);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        self.expect(Token::RBrace)?;
        Ok(Expr::Object(entries))
    }

    fn parse_object_key(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            Token::Ident(name) => {
                let key = name.clone();
                self.advance();
                Ok(key)
            }
            Token::String(value) => {
                let key = value.clone();
                self.advance();
                Ok(key)
            }
            Token::Number(crate::Value::Int(number)) => {
                let key = number.to_string();
                self.advance();
                Ok(key)
            }
            Token::Number(crate::Value::Float(number)) => {
                let key = number.to_string();
                self.advance();
                Ok(key)
            }
            token => Err(ParseError::UnexpectedToken {
                token: token.clone(),
                expected: "an object key".to_string(),
            }),
        }
    }

    fn parse_call(&mut self, name: String) -> Result<Expr, ParseError> {
        self.expect(Token::LParen)?;

        let mut args = Vec::new();

        if self.peek() == &Token::RParen {
            self.expect(Token::RParen)?;
            return Ok(Expr::Call { name, args });
        }

        loop {
            args.push(self.parse_expr()?);

            if self.peek() != &Token::Comma {
                break;
            }

            self.advance();
        }

        self.expect(Token::RParen)?;
        Ok(Expr::Call { name, args })
    }

    fn parse_path_from_name(&mut self, name: String) -> Result<Expr, ParseError> {
        let mut segments = Vec::new();
        segments.push(PathSegment::Ident(name));

        while self.at_path_segment() {
            if self.peek() == &Token::Dot {
                self.advance();

                match self.peek() {
                    Token::Ident(name) => {
                        segments.push(PathSegment::Ident(name.clone()));
                        self.advance();
                    }
                    Token::Number(crate::Value::Int(i)) => {
                        segments.push(PathSegment::Index(*i as usize));
                        self.advance();
                    }
                    token => {
                        return Err(ParseError::UnexpectedToken {
                            token: token.clone(),
                            expected: "an identifier or index".to_string(),
                        });
                    }
                }
            } else {
                self.advance();

                match self.peek() {
                    Token::Number(crate::Value::Int(i)) => {
                        segments.push(PathSegment::Index(*i as usize));
                        self.advance();
                    }
                    token => {
                        return Err(ParseError::UnexpectedToken {
                            token: token.clone(),
                            expected: "an integer index".to_string(),
                        });
                    }
                }

                self.expect(Token::RBracket)?;
            }
        }

        Ok(Expr::Path(segments))
    }

    fn at_path_segment(&self) -> bool {
        self.peek() == &Token::Dot || self.peek() == &Token::LBracket
    }
}
