//! Component discovery for site builds and the component gallery.
//!
//! Components may be flat files (`components/button.html` or
//! `components/icon.svg`) or directories (`components/button/button.html`).
//! Flat files take precedence when both shapes exist for the same name, and
//! `.html` wins over `.svg` with a warning. Each component may have optional
//! CSS and script (`.js`/`.ts`) siblings and preview-prop JSON files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::runtime::component_assets::SiblingJs;

mod discover;
mod preview;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::discover::{component_group, discover, relative_path};
pub use self::preview::{PreviewError, list_preview_variants};

/// A discovered component, either flat or inside a directory.
#[derive(Debug, Clone)]
pub struct ComponentEntry {
    /// Component name, used as tag stem and island name.
    pub name: String,

    /// Absolute path to the `.html` or `.svg` template.
    pub html_path: PathBuf,

    /// Absolute path to the optional `<name>.css` file.
    pub css_path: Option<PathBuf>,

    /// Script sibling found next to the template, if any.
    ///
    /// `.ts` wins over `.js` when both exist. A TypeScript path is the source
    /// file, not compiled JavaScript.
    pub script: Option<SiblingJs>,
}

/// A single preview variation of a component.
#[derive(Debug, Clone)]
pub struct Variant {
    /// `None` for the default `<stem>.preview.json`; otherwise the name suffix.
    pub name: Option<String>,
    /// Props deserialized from the preview JSON file.
    pub props: insular_core::Props,
}
