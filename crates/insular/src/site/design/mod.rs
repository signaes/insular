//! Design-system token processing.
//!
//! Supports a single [DESIGN.md](https://github.com/google-labs-code/design.md)
//! file per project. YAML front matter is parsed into CSS custom properties and
//! emitted as `out/insular-tokens.css`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// Aliases for serde_yaml variants to keep the code readable.
use serde_yaml::Value;

mod flatten;
mod frontmatter;
mod names;
mod system;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::frontmatter::front_matter_range;
pub use self::names::format_font_family;
pub use self::system::{DesignError, DesignSystem};
