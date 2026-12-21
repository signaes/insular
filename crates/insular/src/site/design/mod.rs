//! Design-system token processing.
//!
//! Supports a single [DESIGN.md](https://github.com/google-labs-code/design.md)
//! file per project. Generic YAML front matter is parsed by `design-md` into
//! CSS custom properties and emitted as `out/insular-tokens.css`.

mod system;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub use self::system::{DesignError, DesignSystem};
pub use design_md::{format_font_family, front_matter_range};
