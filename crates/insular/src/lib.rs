//! `insular` is an HTML component library for Rust.
//!
//! In v0.1 it is a static-site generator over plain `.html` pages, layouts, and
//! components. In 0.2 the same templates will also compile to typed Rust
//! builders that emit [`mrk::Node`] trees.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub use crate::site::{BuildOptions, BuildReport, Site, SiteError};
pub use insular_core::{
    Diagnostic, JsonError, PageAnalysis, Props, Slots, Template, TemplateError, Value, ValueError,
};
pub use mrk::{Element, Node, Renderable, nodes, render};

pub mod site;
