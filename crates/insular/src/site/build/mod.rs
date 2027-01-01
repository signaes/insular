//! Site building, checking, and loading.

mod build_run;
mod check;
mod check_assets;
mod check_html_page;
mod check_markdown_page;
mod collections;
mod component_outputs;
mod dynamic;
mod dynamic_path;
mod error;
mod islands;
mod layout;
mod motion_bundles;
mod options;
mod output;
mod page;
mod page_write;
mod prepare;
mod props;
mod salt_bundles;
mod sidecar;
mod site;
mod sitemap;
mod sitemap_glob;
mod tasks;
mod theme;
mod tokens;
mod tsx_components;
mod usage;
mod write;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use error::SiteError;
pub use options::{BuildOptions, BuildReport};
pub use site::Site;

pub(crate) use crate::runtime::paths::{is_full_document, output_path_for_page, url_for_page};
pub(crate) use crate::site::pipeline::render::{RenderSource, RenderTask};
pub(crate) use sidecar::SidecarValue;
