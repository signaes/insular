//! Regular component client-asset planning.
//!
//! This module collects non-island component definitions used by a template,
//! resolves their sibling `.css` and `.js`/`.ts` files, and injects the
//! `<link>` / `<script>` tags for already-resolved asset URLs. A sibling
//! `.ts` file is preferred over `.js` and is emitted as JavaScript. Assets are
//! deduplicated by component tag, so multiple instances of the same component
//! on a page produce a single tag.
//!
//! # Runtime rendering hosts
//!
//! Rendering hosts that depend on `insular` with `default-features = false`
//! (no `site` feature) can use [`plan_template_assets`] for a single parsed
//! template or [`plan_page_assets`] for a page template plus its optional
//! layout template. Pass the site's `components/` directory as
//! `components_root`:
//!
//! ```ignore
//! let page = insular::Template::parse_page_file(&page_path)?;
//! let layout = insular::Template::parse_file(&layout_path)?;
//! let plan = insular::component_assets::plan_page_assets(
//!     &page.template,
//!     Some(&layout),
//!     &root.join("components"),
//! );
//! for (stem, css) in &plan.css {
//!     // `css.logical_url` is `/components/<stem>.css`
//!     // `css.source` is the sibling `.css` file on disk
//! }
//! for (stem, js) in &plan.js {
//!     // `js.logical_url` is `/components/<stem>.js`
//!     // `js.sibling` is either `SiblingJs::TypeScript` or `JavaScript`
//! }
//! ```
//!
//! The plan contains only regular components: components used as islands are
//! excluded because island assets link their own siblings. Nested components
//! and component slot content are included, `.ts` is preferred over `.js`,
//! and CSS and JavaScript are returned separately.
//!
//! # Logical URL convention
//!
//! Component assets use the logical URL convention
//! `/components/<stem>.css` and `/components/<stem>.js`, where `<stem>` is
//! the component path relative to `components/` without its `.html`
//! extension (for example `about/team` for `components/about/team.html`).
//! [`component_css_url`] and [`component_js_url`] format these URLs. The
//! static build hashes each logical URL into `assets.json` and writes the
//! hashed file under the output directory; a `.ts` sibling is emitted at the
//! same `.js` logical URL.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::{ComponentDef, Node, Template};

mod defs;
mod inject;
mod plan;
mod siblings;
mod stems;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::defs::{collect_component_defs, sibling_assets};
pub use self::inject::inject_component_assets;
pub use self::plan::{
    ComponentAssetPlan, ComponentCssAsset, ComponentJsAsset, component_css_url, component_js_url,
    plan_page_assets, plan_template_assets, resolve_component_assets,
};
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
