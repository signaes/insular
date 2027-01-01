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
//!
//! Without the `site` feature the crate still exposes [`ViewEngine`], the
//! [`view_engine::metadata_from_nodes`] and [`view_engine::metadata_from_html`]
//! helpers, and the [`salt_assets`] module. Together they derive a
//! [`RenderMetadata`] / [`SaltUsage`] from rendered nodes or HTML, name and
//! generate the same tree-shaken `salt-<hash>.js` bundle the static build
//! writes, and inject its script tag into rendered HTML or a `mrk::Node`
//! tree, so a framework rendering live pages can ship the client runtime.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]
// Without the site pipeline the view engine uses only a subset of the runtime
// support modules; the remaining re-exports stay available for feature parity.
#![cfg_attr(not(feature = "site"), allow(dead_code, unused_imports))]

#[cfg(feature = "site")]
pub use crate::site::{BuildOptions, BuildReport, Site, SiteError};
pub use crate::view_engine::{
    ComponentAssets, MotionUsage, RenderMetadata, SaltUsage, SiblingJs, ViewEngine, ViewEngineError,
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

/// Salt client-bundle helpers for rendering hosts.
///
/// Available with or without the `site` feature. These are the same scanners,
/// bundle generator, and script injectors the static-site build uses, so a
/// host that renders pages itself emits the identical `salt-<hash>.js` bundle
/// the build would write:
///
/// - [`collect_usage`] / [`collect_usage_from_nodes`] derive a [`SaltUsage`]
///   from rendered HTML or a `mrk::Node` tree.
/// - [`bundle_name`] returns the deterministic `salt-<hash>.js` file name and
///   [`generate_bundle`] returns the tree-shaken bundle body (empty for an
///   empty usage).
/// - [`inject_salt_script`] injects the `<script type="module" src="...">`
///   tag into rendered HTML; [`inject_salt_script_nodes`] appends the same
///   script element at the end of a `mrk::Node` tree's `<body>` (and skips it
///   for an empty usage).
pub mod salt_assets {
    pub use crate::runtime::salt_assets::{
        SaltUsage, bundle_name, collect_usage, collect_usage_from_nodes, generate_bundle,
        inject_salt_script, inject_salt_script_nodes,
    };
}

/// Motion client-bundle helpers for rendering hosts.
///
/// Available with or without the `site` feature. Mirrors [`salt_assets`]: scan
/// rendered output for motion features, name and generate the tree-shaken
/// `motion-<hash>.js` bundle, and inject its script and safety styles.
pub mod motion_assets {
    pub use crate::runtime::motion_assets::{
        MOTION_CSS_ASSET_BUDGET, MotionFeature, MotionStyles, MotionUsage, bundle_name,
        collect_styles_from_html, collect_styles_from_nodes, collect_usage,
        collect_usage_from_nodes, collect_usage_from_template, generate_bundle,
        inject_motion_rule_styles, inject_motion_rule_styles_nodes, inject_motion_script,
        inject_motion_script_nodes, inject_motion_styles, inject_motion_styles_nodes, styles_name,
    };
}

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
