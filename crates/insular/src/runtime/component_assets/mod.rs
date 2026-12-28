//! Regular component asset helpers.
//!
//! This module collects non-island component definitions used on a page and
//! injects `<link>` / `<script>` tags for their sibling `.css` and `.js` files.
//! A sibling `.ts` file is preferred over `.js` and is transpiled to JavaScript
//! at build time. Assets are deduplicated by component tag, so multiple
//! instances of the same component on a page produce a single tag.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::{ComponentDef, Node, Template};

mod defs;
mod inject;
mod siblings;
mod stems;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::defs::{collect_component_defs, sibling_assets};
pub use self::inject::inject_component_assets;
pub(crate) use self::siblings::resolve_sibling_assets;
pub use self::stems::{asset_stem, regular_asset_stems};

/// Resolved JavaScript sibling for a component.
///
/// Components may have either a `.js` or a `.ts` sibling. TypeScript siblings
/// are transpiled to JavaScript before being emitted to the output directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SiblingJs {
    /// A plain JavaScript file, copied verbatim.
    JavaScript(PathBuf),

    /// A TypeScript file, transpiled to JavaScript during the build.
    TypeScript(PathBuf),
}

impl SiblingJs {
    /// Path to the source file on disk.
    pub fn path(&self) -> &Path {
        match self {
            SiblingJs::JavaScript(path) | SiblingJs::TypeScript(path) => path,
        }
    }

    /// Whether the source is TypeScript and needs transpilation.
    pub fn is_typescript(&self) -> bool {
        matches!(self, SiblingJs::TypeScript(_))
    }
}
