//! Static-site model: loads a directory of pages, layouts, data, and static
//! assets, then checks or builds the site.

pub mod assets;
pub mod build;
pub mod component_assets;
pub mod components;
pub mod config;
pub mod css;
pub mod design;
pub mod images;
pub mod index;
pub mod island_assets;
pub mod js_view_codegen;
pub mod markdown;
pub mod pipeline;
pub mod props;
pub mod salt_assets;
pub mod test_runner;

pub use crate::site::build::{BuildOptions, BuildReport, Site, SiteError};
pub use crate::site::config::{ConfigError, PropCheck, SiteConfig, UrlStyle};
pub use crate::site::index::{IndexError, SiteIndex};
