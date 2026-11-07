//! Expression lexer, parser, and evaluator.
//!
//! Expressions appear inside `{{ }}` interpolation and directive attribute
//! values such as `:if="user.active"`.

pub mod ast;
pub mod eval;
pub mod lexer;
pub mod parser;
pub mod token;

pub use crate::expr::ast::{Expr, PathSegment};
pub use crate::expr::eval::{ExprFunctions, NoFunctions, eval, eval_with_functions};
pub use crate::expr::lexer::{LexError, lex};
pub use crate::expr::parser::{ParseError, parse};

/// Either a lexer or parser error.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprError {
    /// Lexer error.
    Lex(LexError),

    /// Parser error.
    Parse(ParseError),
}

impl std::fmt::Display for ExprError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExprError::Lex(err) => err.fmt(f),
            ExprError::Parse(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for ExprError {}

impl From<LexError> for ExprError {
    fn from(err: LexError) -> Self {
        ExprError::Lex(err)
    }
}

impl From<ParseError> for ExprError {
    fn from(err: ParseError) -> Self {
        ExprError::Parse(err)
    }
}
