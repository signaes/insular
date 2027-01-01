//! Build-time generation of JavaScript island views from analyzed insular
//! component templates.
//!
//! M8.3 supports a single root element with literal tags, static and
//! interpolated attributes/text, and the directives `:if`, `:else-if`,
//! `:else`, `:each`, and `:html`. Child components, slots, `<template>`
//! fragments, and multiple roots remain unsupported and produce clear errors.

use std::collections::BTreeMap;
use std::fmt::Write;

use insular_core::Value;
use insular_core::expr::{Expr, PathSegment};
use insular_core::template::ast::{
    AttrChunk, Attribute, BuiltinComponent, ComponentCall, Directive, Element, Node, SaltArg,
    SaltBinding, Template, TextChunk,
};
use insular_core::template::motion::MotionStyleMode;

mod children;
mod expr;
mod generate;
mod js;
mod motion_component;
mod props;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::generate::{generate_view, generate_view_with_mode};

/// Error produced while generating a JavaScript view.
#[derive(Debug, Clone, PartialEq)]
pub enum JsCodegenError {
    /// The template has no root node.
    EmptyTemplate,

    /// The template has more than one significant root node.
    MultipleRoots,

    /// The root or a child node is a kind that this milestone does not yet
    /// generate.
    UnsupportedNode {
        /// Human-readable description of what is unsupported.
        what: &'static str,
    },
}

impl std::fmt::Display for JsCodegenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "cannot generate a view for an empty template"),
            Self::MultipleRoots => write!(f, "codegen requires a single root element"),
            Self::UnsupportedNode { what } => {
                write!(f, "unsupported for JS view codegen: {what}")
            }
        }
    }
}

impl std::error::Error for JsCodegenError {}

/// Local variable scope used when generating expressions inside `:each` loops.
#[derive(Debug, Clone, Default)]
struct Scope {
    /// Maps a local name to the JS expression that holds its value.
    locals: BTreeMap<String, String>,

    /// Motion style delivery mode passed to generated `motionVNode` calls.
    motion_styles: MotionStyleMode,
}

impl Scope {
    /// Return the JS expression for the base object of a path root, or `None`
    /// when the root refers to `model`.
    fn base(&self, name: &str) -> Option<&str> {
        self.locals.get(name).map(String::as_str)
    }

    /// Add a local binding.
    fn with(&self, name: &str, expression: &str) -> Self {
        let mut next = self.clone();
        next.locals.insert(name.to_string(), expression.to_string());
        next
    }
}
