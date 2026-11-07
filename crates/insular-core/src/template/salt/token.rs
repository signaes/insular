//! Tokens produced by the Salt lexer.

/// A single lexical token in a Salt expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    /// `@`
    At,

    /// `.`
    Dot,

    /// `[`
    LBracket,

    /// `]`
    RBracket,

    /// `(`
    LParen,

    /// `)`
    RParen,

    /// `{`
    LBrace,

    /// `}`
    RBrace,

    /// `,`
    Comma,

    /// `:`
    Colon,

    /// Identifier or keyword.
    Ident(String),

    /// String literal value without surrounding quotes.
    String(String),

    /// End of input.
    Eof,
}
