//! Site configuration parsed from `insular.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::template::analyze::Aliases;
use insular_core::template::validate_tag_name;
use insular_core::{JsonError, Value};

mod error;
mod load;
mod parse;
mod sections;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod types;

pub use self::error::ConfigError;
pub use self::load::load;
pub use self::types::{
    CssConfig, DesignConfig, ImageConfig, MotionConfig, PropCheck, SiteConfig, UrlStyle,
};
pub use insular_core::template::motion::MotionStyleMode;
