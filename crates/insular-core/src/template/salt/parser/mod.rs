//! Salt recursive-descent parser.

mod args;
mod object;

#[cfg(test)]
mod tests;

use crate::template::salt::ast::{SaltAction, SaltBinding};
use crate::template::salt::token::Token;

/// A parse error with a token position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Token index where the error occurred.
    pub position: usize,

    /// Human-readable message.
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at token {}", self.message, self.position)
    }
}

/// Parse a Salt binding from an attribute name such as
/// `@click.prevent-default[esc]`.
pub fn parse_binding(source: &str) -> Result<SaltBinding, ParseError> {
    let tokens = crate::template::salt::lexer::lex(source).map_err(|err| ParseError {
        position: 0,
        message: err.to_string(),
    })?;
    let mut parser = Parser::new(&tokens);
    parser.binding()
}

/// Parse a Salt action from an attribute value such as
/// `toggle('.menu', 'open')`.
pub fn parse_action(source: &str) -> Result<SaltAction, ParseError> {
    let tokens = crate::template::salt::lexer::lex(source).map_err(|err| ParseError {
        position: 0,
        message: err.to_string(),
    })?;
    let mut parser = Parser::new(&tokens);
    let action = parser.action()?;
    parser.expect(Token::Eof)?;
    Ok(action)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Token {
        self.tokens.get(self.pos).cloned().unwrap_or(Token::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.peek();

        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParseError> {
        let token = self.advance();

        if std::mem::discriminant(&token) == std::mem::discriminant(&expected) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{expected:?}`, found `{token:?}`")))
        }
    }

    fn error(&self, message: String) -> ParseError {
        ParseError {
            position: self.pos,
            message,
        }
    }

    fn binding(&mut self) -> Result<SaltBinding, ParseError> {
        self.expect(Token::At)?;
        let event = self.expect_ident("salt event name")?;

        let mut modifiers = Vec::new();

        while self.peek() == Token::Dot {
            self.advance();
            modifiers.push(self.expect_ident("salt modifier")?);
        }

        let filters = if self.peek() == Token::LBracket {
            self.advance();
            let list = self.ident_list(Token::RBracket, "salt filter")?;
            self.expect(Token::RBracket)?;
            list
        } else {
            Vec::new()
        };

        // A binding may be followed by nothing (attribute value carries the
        // action) or by an action directly (used in test helpers).
        let action = if self.peek() == Token::Eof {
            None
        } else {
            Some(self.action()?)
        };

        Ok(SaltBinding {
            event,
            modifiers,
            filters,
            action,
        })
    }

    fn action(&mut self) -> Result<SaltAction, ParseError> {
        let mut name = self.expect_ident("salt action name")?;

        while self.peek() == Token::Dot {
            self.advance();
            name.push('-');
            name.push_str(&self.expect_ident("salt action name")?);
        }

        self.expect(Token::LParen)?;

        let args = if self.peek() == Token::RParen {
            Vec::new()
        } else {
            self.args()?
        };

        self.expect(Token::RParen)?;

        Ok(SaltAction { name, args })
    }

    fn expect_ident(&mut self, context: &str) -> Result<String, ParseError> {
        match self.advance() {
            Token::Ident(name) => Ok(name),
            token => Err(self.error(format!("expected {context}, found `{token:?}`"))),
        }
    }

    fn expect_string(&mut self, context: &str) -> Result<String, ParseError> {
        match self.advance() {
            Token::String(value) => Ok(value),
            token => Err(self.error(format!("expected {context}, found `{token:?}`"))),
        }
    }
}
