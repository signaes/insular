//! Recursive-descent parser for `insular` template expressions.

mod precedence;
mod primary;

#[cfg(test)]
mod tests;

use crate::expr::ast::Expr;
use crate::expr::token::Token;

/// An error produced by the expression parser.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    /// An unexpected token was encountered.
    UnexpectedToken {
        /// The token that was found.
        token: Token,

        /// Human-readable description of what was expected.
        expected: String,
    },

    /// The input ended before the expression was complete.
    UnexpectedEnd,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::UnexpectedToken { token, expected } => {
                write!(f, "unexpected token {token:?}, expected {expected}")
            }
            ParseError::UnexpectedEnd => write!(f, "unexpected end of expression"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse an expression string into an AST.
pub fn parse(input: &str) -> Result<Expr, crate::expr::ExprError> {
    let tokens = crate::expr::lexer::lex(input)?;
    let mut parser = Parser::new(&tokens);
    let expr = parser.parse_expr()?;

    parser.expect(Token::Eof)?;

    Ok(expr)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn parse_expr(&mut self) -> Result<Expr, ParseError> {
        self.parse_conditional()
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParseError> {
        match self.peek() {
            token if *token == expected => {
                self.advance();
                Ok(())
            }
            token => Err(ParseError::UnexpectedToken {
                token: token.clone(),
                expected: format!("{expected:?}"),
            }),
        }
    }

    fn peek(&self) -> &Token {
        static EOF: Token = Token::Eof;
        self.tokens.get(self.pos).unwrap_or(&EOF)
    }

    fn advance(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }
}
