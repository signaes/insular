//! Island asset helpers shared between site builds and the gallery server.
//!
//! This module collects island component definitions from analyzed templates,
//! generates client-side `view.js` modules from component markup, and injects
//! the `<link>` and `<script>` tags needed to hydrate islands at runtime.
//!
//! Sibling `.ts` files are preferred over `.js` and transpiled to JavaScript
//! before being emitted.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::{ComponentDef, Node, Template};

pub use crate::runtime::component_assets::SiblingJs;
pub use crate::runtime::js_view_codegen::{JsCodegenError, generate_view, generate_view_with_mode};

mod defs;
mod inject;
mod names;
mod runtime;
mod siblings;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::defs::collect_island_defs;
pub use self::inject::inject_island_assets;
pub use self::names::{collect_island_names, collect_island_names_from_nodes};
pub use self::runtime::RUNTIME_MODULES;
pub use self::siblings::{island_name_for, island_sibling_assets};
