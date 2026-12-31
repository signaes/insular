//! Operator-precedence parsing levels.

use crate::expr::ast::Expr;
use crate::expr::token::Token;

use super::{ParseError, Parser};

impl Parser<'_> {
    pub(super) fn parse_conditional(&mut self) -> Result<Expr, ParseError> {
        let test = self.parse_or()?;

        if self.peek() != &Token::Question {
            return Ok(test);
        }

        self.advance();
        let consequent = self.parse_expr()?;
        self.expect(Token::Colon)?;
        let alternate = self.parse_expr()?;

        Ok(Expr::Conditional {
            test: Box::new(test),
            consequent: Box::new(consequent),
            alternate: Box::new(alternate),
        })
    }

    pub(super) fn parse_or(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_and()?;

        while self.peek() == &Token::Or {
            self.advance();
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_cmp()?;

        while self.peek() == &Token::And {
            self.advance();
            let right = self.parse_cmp()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, ParseError> {
        let left = self.parse_coalesce()?;

        match self.peek() {
            Token::Eq => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Eq(Box::new(left), Box::new(right)))
            }
            Token::Ne => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Ne(Box::new(left), Box::new(right)))
            }
            Token::Lt => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Lt(Box::new(left), Box::new(right)))
            }
            Token::Le => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Le(Box::new(left), Box::new(right)))
            }
            Token::Gt => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Gt(Box::new(left), Box::new(right)))
            }
            Token::Ge => {
                self.advance();
                let right = self.parse_coalesce()?;
                Ok(Expr::Ge(Box::new(left), Box::new(right)))
            }
            _ => Ok(left),
        }
    }

    fn parse_coalesce(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;

        while self.peek() == &Token::Coalesce {
            self.advance();
            let right = self.parse_unary()?;
            left = Expr::Coalesce(Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if self.peek() == &Token::Bang {
            self.advance();
            let inner = self.parse_unary()?;
            return Ok(Expr::Not(Box::new(inner)));
        }

        self.parse_primary()
    }
}
