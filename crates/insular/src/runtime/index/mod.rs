//! Site file indexing: discovers pages, sidecars, layouts, data files, and
//! static assets under a site root.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

mod error;
mod layouts_data;
mod scan;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod util;

pub use self::error::IndexError;
pub use self::scan::index;

/// Indexed site files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SiteIndex {
    /// Page HTML files keyed by root-relative path.
    pub pages: BTreeMap<PathBuf, PageEntry>,

    /// Dynamic page templates keyed by root-relative path.
    pub dynamic_pages: BTreeMap<PathBuf, DynamicPageEntry>,

    /// Layout HTML files keyed by layout name.
    pub layouts: BTreeMap<String, PathBuf>,

    /// Data JSON files keyed by stem.
    pub data: BTreeMap<String, String>,

    /// Collection records keyed by collection name, then by record filename.
    ///
    /// The outer map holds the collection; the inner map holds individual
    /// records sorted by filename. Values are the raw JSON source so the
    /// build step can produce diagnostics with file paths.
    pub collections: BTreeMap<String, BTreeMap<PathBuf, String>>,

    /// Markdown content pages keyed by root-relative path.
    pub content: BTreeMap<PathBuf, ContentEntry>,

    /// Static files keyed by root-relative path.
    pub static_files: BTreeMap<PathBuf, PathBuf>,
}

/// A static page and its optional sidecar file.
#[derive(Debug, Clone, PartialEq)]
pub struct PageEntry {
    /// Root-relative path keyed by the `.html` or `.tsx` source file.
    pub source_path: PathBuf,

    /// Contents of the optional `<stem>.json` sidecar, if present.
    pub sidecar: Option<String>,
}

/// A markdown content page and its optional sidecar file.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentEntry {
    /// Root-relative path to the `.md` file.
    pub md_path: PathBuf,

    /// Contents of the optional `<stem>.json` sidecar, if present.
    pub sidecar: Option<String>,
}

/// A dynamic page template and its required sidecar.
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicPageEntry {
    /// Root-relative path to the `.html` or `.tsx` file.
    pub source_path: PathBuf,

    /// Contents of the matching `<stem>.json` sidecar.
    pub sidecar: String,
}
