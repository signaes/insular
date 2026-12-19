//! CSS processing: validation, design-token generation, asset URL
//! rewriting, and local-scope prefixing.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;
use mrk::Renderable;

mod rewrite;
mod scope;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod url_scan;
mod validate;

pub use self::rewrite::rewrite_urls;
pub use self::scope::{CssScopeError, scope_css};
pub use self::validate::{files_to_validate, generate_tokens_css, validate_file};
