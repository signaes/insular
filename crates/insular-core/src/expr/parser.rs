//! Recursive-descent parser for `insular` template expressions.

use crate::expr::ast::{Expr, PathSegment};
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
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_and()?;

        while self.peek() == Some(&Token::Or) {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_cmp()?;

        while self.peek() == Some(&Token::And) {
            self.advance();
            let right = self.parse_cmp()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, ParseError> {
        let left = self.parse_coalesce()?;

        match self.peek() {
            Some(Token::Eq) => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Eq(Box::new(left), Box::new(right)))
            }
            Some(Token::Ne) => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Ne(Box::new(left), Box::new(right)))
            }
            Some(Token::Lt) => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Lt(Box::new(left), Box::new(right)))
            }
            Some(Token::Le) => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Le(Box::new(left), Box::new(right)))
            }
            Some(Token::Gt) => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Gt(Box::new(left), Box::new(right)))
            }
            Some(Token::Ge) => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Ge(Box::new(left), Box::new(right)))
            }
            _ => Ok(left),
        }
    }

    fn parse_coalesce(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;

        while self.peek() == Some(&Token::Coalesce) {
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::Coalesce(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if self.peek() == Some(&Token::Bang) {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(Expr::Not(Box::new(inner)));
        }

        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        match self.peek() {
            Some(Token::True) => {
                self.advance();
                Ok(Expr::Literal(crate::Value::Bool(true)))
            }
            Some(Token::False) => {
                self.advance();
                Ok(Expr::Literal(crate::Value::Bool(false)))
            }
            Some(Token::Null) => {
                self.advance();
                Ok(Expr::Literal(crate::Value::Null))
            }
            Some(Token::String(s)) => {
                let value = s.clone();
                self.advance();
                Ok(Expr::Literal(crate::Value::from(value)))
            }
            Some(Token::Number(n)) => {
                let value = n.clone();
                self.advance();
                Ok(Expr::Literal(value))
            }
            Some(Token::Ident(name)) => {
                let name = name.clone();
                self.advance();
                if self.peek() == Some(&Token::LParen) {
                    self.parse_call(name)
                } else {
                    self.parse_path_from_name(name)
                }
            }
            Some(Token::LParen) => {
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(Token::RParen)?;
                Ok(expr)
            }
            Some(token) => Err(ParseError::UnexpectedToken {
                token: token.clone(),
                expected: "a value or path".to_string(),
            }),
            None => Err(ParseError::UnexpectedEnd),
        }
    }

    fn parse_call(&mut self, name: String) -> Result<Expr, ParseError> {
        self.expect(Token::LParen)?;

        let mut args = Vec::new();
        if self.peek() != Some(&Token::RParen) {
            loop {
                args.push(self.parse_expr()?);
                if self.peek() == Some(&Token::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }

        self.expect(Token::RParen)?;
        Ok(Expr::Call { name, args })
    }

    fn parse_path_from_name(&mut self, name: String) -> Result<Expr, ParseError> {
        let mut segments = Vec::new();
        segments.push(PathSegment::Ident(name));

        while self.peek() == Some(&Token::Dot) || self.peek() == Some(&Token::LBracket) {
            if self.peek() == Some(&Token::Dot) {
                self.advance();

                match self.peek() {
                    Some(Token::Ident(name)) => {
                        segments.push(PathSegment::Ident(name.clone()));
                        self.advance();
                    }
                    Some(Token::Number(crate::Value::Int(i))) => {
                        segments.push(PathSegment::Index(*i as usize));
                        self.advance();
                    }
                    Some(token) => {
                        return Err(ParseError::UnexpectedToken {
                            token: token.clone(),
                            expected: "an identifier or index".to_string(),
                        });
                    }
                    None => return Err(ParseError::UnexpectedEnd),
                }
            } else {
                self.advance();

                match self.peek() {
                    Some(Token::Number(crate::Value::Int(i))) => {
                        segments.push(PathSegment::Index(*i as usize));
                        self.advance();
                    }
                    Some(token) => {
                        return Err(ParseError::UnexpectedToken {
                            token: token.clone(),
                            expected: "an integer index".to_string(),
                        });
                    }
                    None => return Err(ParseError::UnexpectedEnd),
                }

                self.expect(Token::RBracket)?;
            }
        }

        Ok(Expr::Path(segments))
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParseError> {
        match self.peek() {
            Some(token) if *token == expected => {
                self.advance();
                Ok(())
            }
            Some(token) => Err(ParseError::UnexpectedToken {
                token: token.clone(),
                expected: format!("{expected:?}"),
            }),
            None => Err(ParseError::UnexpectedEnd),
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_path() {
        let expr = parse("user.name").unwrap();
        assert_eq!(
            expr,
            Expr::Path(vec![
                PathSegment::Ident("user".to_string()),
                PathSegment::Ident("name".to_string()),
            ])
        );
    }

    #[test]
    fn parses_comparison() {
        let expr = parse("user.age >= 18").unwrap();
        assert!(matches!(expr, Expr::Ge(_, _)));
    }

    #[test]
    fn parses_boolean_precedence() {
        let expr = parse("a || b && c").unwrap();
        assert!(matches!(expr, Expr::Or(_, _)));
    }

    #[test]
    fn parses_coalesce() {
        let expr = parse("a ?? b").unwrap();
        assert!(matches!(expr, Expr::Coalesce(_, _)));
    }

    #[test]
    fn collects_root_identifiers() {
        let expr = parse("user.name || item.0.label").unwrap();
        let roots = expr.root_identifiers();
        assert_eq!(roots, vec!["user".to_string(), "item".to_string()]);
    }

    #[test]
    fn parses_bracket_index() {
        let expr = parse("collections.blog[0].title").unwrap();
        assert_eq!(
            expr,
            Expr::Path(vec![
                PathSegment::Ident("collections".to_string()),
                PathSegment::Ident("blog".to_string()),
                PathSegment::Index(0),
                PathSegment::Ident("title".to_string()),
            ])
        );
    }

    #[test]
    fn bracket_index_requires_integer() {
        assert!(parse("items[foo]").is_err());
    }
}
