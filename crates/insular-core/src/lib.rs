//! Core model, analyzer, and interpreter for the `insular` component library.
//!
//! This crate is intentionally separate from the `insular` facade so that the
//! proc macro crate introduced in 0.2 can depend on the analyzer without
//! creating a dependency cycle.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

pub mod error;
pub mod expr;
pub mod json;
pub mod template;
pub mod value;

pub use crate::error::{Diagnostic, TemplateError};
pub use crate::json::JsonError;
pub use crate::template::{PageAnalysis, Template, render as render_template};
pub use crate::value::{Props, Slots, Value, ValueError};
