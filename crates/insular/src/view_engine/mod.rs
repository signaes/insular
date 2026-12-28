//! Runtime view engine for rendering insular components and pages outside of
//! a full static-site build.
//!
//! `ViewEngine` is the entry point for Path 2: it loads `components/`,
//! `pages/`, and `layouts/` from a root directory and exposes methods to
//! render fragments or whole pages with a caller-supplied props bag. It is
//! framework-neutral: it returns `String` HTML or `Vec<mrk::Node>`, leaving
//! HTTP responses and asset serving to the caller.

mod assets;
mod collections;
mod content;
mod error;
mod page;
mod props;
mod render;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use insular_core::Value;

pub use self::assets::ComponentAssets;
pub use self::error::ViewEngineError;
pub use crate::runtime::component_assets::SiblingJs;
pub use crate::runtime::salt_assets::SaltUsage;

use crate::runtime::components::ComponentEntry;
use crate::runtime::config::SiteConfig;
use crate::runtime::index::{ContentEntry, PageEntry};

/// Client-side asset requirements discovered from a rendered fragment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderMetadata {
    /// Island names stamped in the rendered output.
    pub islands: BTreeSet<String>,

    /// Salt feature usage found in the rendered output.
    pub salt: SaltUsage,
}

impl RenderMetadata {
    /// Merge another metadata bag into this one.
    pub fn merge(&mut self, other: &RenderMetadata) {
        self.islands.extend(other.islands.iter().cloned());
        self.salt.actions.extend(other.salt.actions.iter().cloned());
        self.salt
            .modifiers
            .extend(other.salt.modifiers.iter().cloned());
        self.salt.scopes.extend(other.salt.scopes.iter().cloned());
    }
}

/// A loaded view engine ready to render components and pages.
#[derive(Debug, Clone)]
pub struct ViewEngine {
    root: PathBuf,
    config: SiteConfig,
    components: BTreeMap<String, ComponentEntry>,
    pages: BTreeMap<PathBuf, PageEntry>,
    layouts: BTreeMap<String, PathBuf>,
    data: BTreeMap<String, String>,
    collections: BTreeMap<String, Vec<Value>>,
    content: BTreeMap<PathBuf, ContentEntry>,
}

impl ViewEngine {
    /// Load a view engine from a root directory.
    ///
    /// Discovers `components/`, `pages/`, `layouts/`, `collections/`, and
    /// `content/` if they exist. Reads `insular.json` for aliases, default
    /// layout, and other settings when present; missing config uses defaults.
    pub fn load(root: &Path) -> Result<Self, ViewEngineError> {
        let config = crate::runtime::config::load(root)?;
        let index = crate::runtime::index::index(root)?;
        let components: BTreeMap<String, ComponentEntry> =
            crate::runtime::components::discover(&root.join("components"))
                .into_iter()
                .map(|entry| (entry.name.clone(), entry))
                .collect();
        let collections =
            collections::parse_collections(root, &index, config.url_style, &config.site)?;

        Ok(Self {
            root: root.to_path_buf(),
            config,
            components,
            pages: index.pages,
            layouts: index.layouts,
            data: index.data,
            collections,
            content: index.content,
        })
    }

    /// The site configuration used by this engine.
    pub fn config(&self) -> &SiteConfig {
        &self.config
    }

    /// The component registry keyed by tag name.
    pub fn components(&self) -> &BTreeMap<String, ComponentEntry> {
        &self.components
    }

    /// The page index keyed by root-relative path.
    pub fn pages(&self) -> &BTreeMap<PathBuf, PageEntry> {
        &self.pages
    }

    /// The layout index keyed by layout name.
    pub fn layouts(&self) -> &BTreeMap<String, PathBuf> {
        &self.layouts
    }

    /// The view engine root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The data files exposed as props on every page and content render.
    pub fn data(&self) -> &BTreeMap<String, String> {
        &self.data
    }

    /// The parsed collections available to every page and content render.
    pub fn collections(&self) -> &BTreeMap<String, Vec<Value>> {
        &self.collections
    }

    /// The indexed markdown content pages.
    pub fn content(&self) -> &BTreeMap<PathBuf, ContentEntry> {
        &self.content
    }
}

pub(super) fn metadata_from_nodes(nodes: &[mrk::Node]) -> RenderMetadata {
    RenderMetadata {
        islands: crate::runtime::island_assets::collect_island_names_from_nodes(nodes),
        salt: crate::runtime::salt_assets::collect_usage_from_nodes(nodes),
    }
}

#[cfg(test)]
mod tests;
