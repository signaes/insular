//! Literal HTML element and attribute AST nodes.

use crate::expr::Expr;

use super::{Directive, Node, SaltBinding};

/// A literal HTML element.
#[derive(Debug, Clone)]
pub struct Element {
    /// Lowercase element tag name used for matching and logic.
    pub name: String,

    /// Element tag name as it should appear in output. Lowercase outside
    /// SVG; original case inside SVG.
    pub local_name: String,

    /// Directives attached to this element.
    pub directives: Vec<Directive>,

    /// Salt bindings attached to this element.
    pub salt: Vec<SaltBinding>,

    /// Element attributes.
    pub attributes: Vec<Attribute>,

    /// Child nodes.
    pub children: Vec<Node>,
}

/// An attribute on a literal element or component invocation.
#[derive(Debug, Clone)]
pub struct Attribute {
    /// Attribute name.
    pub name: String,

    /// Attribute value chunks. A bare attribute has one `Static("")` chunk.
    pub value: Vec<AttrChunk>,
}

/// A chunk of an attribute value.
#[derive(Debug, Clone)]
pub enum AttrChunk {
    /// Static text emitted as-is.
    Static(String),

    /// An expression evaluated and escaped at render time.
    Expr(Expr),
}

impl Element {
    /// Return `true` if the element has the named directive.
    pub fn has_directive(&self, name: &str) -> bool {
        self.directives.iter().any(|d| d.name() == name)
    }
}
