//! Content-hashed static assets and component asset helpers.
//!
//! This module builds a manifest that maps logical asset URLs (e.g.
//! `/img/logo.png`) to hashed output URLs (e.g.
//! `/static/img/logo.a1b2c3d4.png`) and exposes the `static()`, `components()`,
//! and `root()` helpers used by template expressions.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Value;
use insular_core::expr::ExprFunctions;
use sha2::{Digest, Sha256};

use crate::site::config::UrlStyle;

mod component_scan;
mod functions;
mod hash;
mod helpers;
mod manifest;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::functions::AssetFunctions;
pub use self::manifest::AssetManifest;

pub(crate) use self::hash::{content_hash, hashed_path, posix_path, walk_sorted};
