//! Static-site model: loads a directory of pages, layouts, data, and static
//! assets, then checks or builds the site.

pub mod assets;
pub mod build;
pub mod css;
pub mod design;
pub mod images;
pub mod mdx;
pub mod pipeline;
mod runtime_imports;
pub mod test_runner;
mod text;
pub mod tsx;
pub mod types_sidecar;

pub use crate::runtime::{
    component_assets, components, config, index, island_assets, js_view_codegen, markdown,
    motion_assets, props, salt_assets,
};
pub use crate::site::build::{BuildOptions, BuildReport, Site, SiteError};
pub use crate::site::config::{
    ConfigError, MotionConfig, MotionStyleMode, PropCheck, SiteConfig, UrlStyle,
};
pub use crate::site::index::{IndexError, SiteIndex};
