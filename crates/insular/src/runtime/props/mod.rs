//! Page prop merging and strict-mode checking.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use insular_core::{Diagnostic, JsonError, Template, Value};

mod check;
mod error;
mod merge;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::check::{check, valid_data_stems};
pub use self::error::{PropError, RESERVED_PROPS};
pub use self::merge::{merge, merge_with_defaults};
