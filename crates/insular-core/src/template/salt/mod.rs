//! Formal lexer and parser for Salt client-side bindings.

pub mod ast;
pub mod lexer;
pub mod parser;
pub mod token;

pub use crate::template::salt::ast::{SaltAction, SaltArg, SaltBinding, ScopeKind};
pub use crate::template::salt::lexer::{LexError, lex};
pub use crate::template::salt::parser::{ParseError, parse_action, parse_binding};
