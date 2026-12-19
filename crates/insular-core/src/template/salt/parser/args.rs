//! Salt action arguments and scope expressions.

use crate::template::salt::ast::{SaltArg, ScopeKind};
use crate::template::salt::token::Token;

use super::{ParseError, Parser};

impl Parser<'_> {
    fn arg(&mut self) -> Result<SaltArg, ParseError> {
        match self.peek() {
            Token::String(value) => {
                self.advance();
                Ok(SaltArg::String(value))
            }
            Token::LBracket => {
                self.advance();
                let items = if self.peek() == Token::RBracket {
                    Vec::new()
                } else {
                    self.string_items()?
                };
                self.expect(Token::RBracket)?;
                Ok(SaltArg::Strings(items))
            }
            Token::LBrace => Ok(SaltArg::Object(self.object()?)),
            Token::Ident(name) if name == "scope" => self.scope(),
            token => Err(self.error(format!("unexpected token `{token:?}` in salt argument"))),
        }
    }

    fn scope(&mut self) -> Result<SaltArg, ParseError> {
        self.advance(); // consume `scope`
        self.expect(Token::LParen)?;
        let kind_str = self.expect_string("salt scope kind")?;
        let kind = match kind_str.as_str() {
            "parent" => ScopeKind::Parent,
            "closest" => ScopeKind::Closest,
            "children" => ScopeKind::Children,
            "siblings" => ScopeKind::Siblings,
            _ => {
                return Err(self.error(format!("unknown salt scope kind `{kind_str}`")));
            }
        };

        let selector = if self.peek() == Token::Comma {
            self.advance();
            Some(self.expect_string("salt scope selector")?)
        } else {
            None
        };

        self.expect(Token::RParen)?;
        Ok(SaltArg::Scope { kind, selector })
    }

    pub(super) fn ident_list(
        &mut self,
        end: Token,
        context: &str,
    ) -> Result<Vec<String>, ParseError> {
        let mut list = Vec::new();

        if self.peek() == end {
            return Ok(list);
        }

        loop {
            list.push(self.expect_ident(context)?);

            if self.peek() != Token::Comma {
                return Ok(list);
            }

            self.advance();
        }
    }

    pub(super) fn args(&mut self) -> Result<Vec<SaltArg>, ParseError> {
        let mut args = Vec::new();

        loop {
            args.push(self.arg()?);

            if self.peek() != Token::Comma {
                return Ok(args);
            }

            self.advance();
        }
    }

    fn string_items(&mut self) -> Result<Vec<String>, ParseError> {
        let mut items = Vec::new();

        loop {
            items.push(self.expect_string("salt array item")?);

            if self.peek() != Token::Comma {
                return Ok(items);
            }

            self.advance();
        }
    }
}
