//! Directive AST node.

use crate::expr::Expr;

/// A directive extracted from an element.
#[derive(Debug, Clone)]
pub enum Directive {
    /// `:each="binding in expr"` or `:each="(binding, index) in expr"`.
    Each {
        /// Loop binding name.
        binding: String,
        /// Optional index binding name.
        index: Option<String>,
        /// Expression evaluated to the list being iterated.
        expr: Expr,
    },

    /// `:if="expr"`.
    If(Expr),

    /// `:else-if="expr"`.
    ElseIf(Expr),

    /// `:else`.
    Else,

    /// `:html="expr"`.
    Html(Expr),

    /// `:island="name"`.
    Island(String),

    /// `:version="x.y.z"`.
    Version(String),

    /// `:bridge` on an `<a>` or `<form>` element.
    Bridge(String),

    /// `:bridge-stream="url"` on any element to open an SSE connection.
    BridgeStream(String),
}

impl Directive {
    /// The directive name without the leading colon.
    pub fn name(&self) -> &'static str {
        match self {
            Directive::Each { .. } => "each",
            Directive::If(_) => "if",
            Directive::ElseIf(_) => "else-if",
            Directive::Else => "else",
            Directive::Html(_) => "html",
            Directive::Island(_) => "island",
            Directive::Version(_) => "version",
            Directive::Bridge(_) => "bridge",
            Directive::BridgeStream(_) => "bridge-stream",
        }
    }
}
