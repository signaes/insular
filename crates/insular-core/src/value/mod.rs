//! The untyped runtime value model used by `insular` templates.
//!
//! [`Value`] is a small JSON-shaped tree. It is intentionally untyped so that
//! templates can receive arbitrary data from JSON sidecars, data files, and
//! Rust code without a generated schema in v0.1.

use std::borrow::Cow;
use std::collections::BTreeMap;

mod conversions;
mod macros;
mod methods;

#[cfg(test)]
mod tests;

pub use mrk::{
    Attribute, AttributeName, AttributeType, AttributeValue, Element, Node, Renderable, TagName,
    nodes, render,
};

/// An untyped value in the `insular` runtime.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// JSON `null`.
    Null,

    /// A boolean.
    Bool(bool),

    /// A signed integer.
    Int(i64),

    /// A floating-point number.
    Float(f64),

    /// A string. Uses `Cow` so static literals are cheap.
    Str(Cow<'static, str>),

    /// A list of values.
    List(Vec<Value>),

    /// A map of values, sorted by key for deterministic output.
    Map(BTreeMap<String, Value>),
}

/// A map of prop names to values, passed to components and pages.
pub type Props = BTreeMap<String, Value>;

/// A collection of default and named slot content.
#[derive(Debug, Clone, Default)]
pub struct Slots {
    /// Nodes that fill the default slot.
    pub default: Vec<Node>,

    /// Nodes that fill named slots, keyed by slot name.
    pub named: BTreeMap<String, Vec<Node>>,
}

/// Errors that can occur when converting a Rust value into a [`Value`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueError {
    /// The integer value does not fit in [`Value::Int`].
    OutOfRange,
}

impl std::fmt::Display for ValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValueError::OutOfRange => write!(f, "integer value out of range for Value::Int"),
        }
    }
}

impl std::error::Error for ValueError {}
