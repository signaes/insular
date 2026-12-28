//! `insular` is an HTML component library for Rust.
//!
//! In v0.1 it is a static-site generator over plain `.html` pages, layouts, and
//! components. In 0.2 the same templates will also compile to typed Rust
//! builders that emit [`mrk::Node`] trees.
//!
//! With the `site` feature (on by default) the crate also exposes the
//! development build-and-watch loop as [`dev::watch`]: it performs the initial
//! build, rebuilds on source changes, yields [`dev::BuildEvent`] outcomes, and
//! stops when the returned [`dev::DevWatch`] is dropped or shut down. It does
//! not serve HTTP or print output, so a framework can embed it next to its own
//! dev server.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]
// Without the site pipeline the view engine uses only a subset of the runtime
// support modules; the remaining re-exports stay available for feature parity.
#![cfg_attr(not(feature = "site"), allow(dead_code, unused_imports))]

#[cfg(feature = "site")]
pub use crate::site::{BuildOptions, BuildReport, Site, SiteError};
pub use crate::view_engine::{
    ComponentAssets, RenderMetadata, SaltUsage, ViewEngine, ViewEngineError,
};
pub use insular_core::{
    Diagnostic, JsonError, PageAnalysis, Props, Slots, Template, TemplateError, Value, ValueError,
};
#[cfg(feature = "macros")]
pub use insular_macros::components;

pub use insular_core;
pub use insular_core::expr::ast::{Expr, PathSegment};
pub use insular_core::expr::eval::eval as eval_expr;
pub use mrk::{
    Attribute, AttributeName, AttributeType, AttributeValue, Element, Node, Renderable, TagName,
    attr, el, nodes, render,
};

pub mod codegen;

pub use crate::runtime::component_assets;

#[cfg(feature = "site")]
pub mod site;

#[cfg(feature = "watch")]
pub mod dev;

#[cfg(feature = "site")]
pub mod ts_compile;

// The view engine uses a subset of the runtime support modules; the rest of
// their API belongs to the site pipeline and is unused when `site` is off.
#[cfg_attr(not(feature = "site"), allow(dead_code))]
mod runtime;

pub mod view_engine;

/// Re-export `mrk-components` so generated builders can reach it through
/// `::insular::mrk_components` without adding a direct dependency.
pub use mrk_components;

/// Render a value to its escaped text representation.
pub fn value_text(value: &Value) -> String {
    value.to_text()
}

/// Evaluate an expression path against props and locals.
pub fn eval_path(segments: &[&str], props: &Props, locals: &Props) -> Value {
    let segments: Vec<PathSegment> = segments
        .iter()
        .map(|s| {
            s.parse::<usize>()
                .map(PathSegment::Index)
                .unwrap_or_else(|_| PathSegment::Ident(s.to_string()))
        })
        .collect();
    eval_expr(&Expr::Path(segments), props, locals)
}

/// Render a slice of `mrk` nodes to an HTML string.
pub fn render_nodes(nodes: &[Node]) -> String {
    nodes.iter().map(Renderable::render).collect::<String>()
}

#[cfg(test)]
mod tests;
