//! Tokens produced by the expression lexer.

/// A token in an `insular` template expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// End of input.
    Eof,

    /// An identifier, e.g. `user` or `items`.
    Ident(String),

    /// A string literal, with quotes removed and escapes processed.
    String(String),

    /// A numeric literal, stored as `Value::Int` or `Value::Float`.
    Number(crate::Value),

    /// The literal `true`.
    True,

    /// The literal `false`.
    False,

    /// The literal `null`.
    Null,

    /// `!`
    Bang,

    /// `||`
    Or,

    /// `&&`
    And,

    /// `==`
    Eq,

    /// `!=`
    Ne,

    /// `<`
    Lt,

    /// `<=`
    Le,

    /// `>`
    Gt,

    /// `>=`
    Ge,

    /// `??`
    Coalesce,

    /// `?` (conditional expression).
    Question,

    /// `:` (conditional or object literal separator).
    Colon,

    /// `{`
    LBrace,

    /// `}`
    RBrace,

    /// `.`
    Dot,

    /// `(`
    LParen,

    /// `)`
    RParen,

    /// `[`
    LBracket,

    /// `]`
    RBracket,

    /// `,`
    Comma,
}
