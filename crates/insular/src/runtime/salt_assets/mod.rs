//! Build-time and runtime generation of the salt client bundle.
//!
//! Salt is a lightweight client-only interactivity layer. The build scans each
//! rendered page for `data-insular-salt-*` attributes, collects the actions and
//! modifiers that are actually used, and emits one or more tree-shaken
//! `salt-<hash>.js` bundles. Pages with identical usage share a bundle; pages
//! without salt do not load any salt code.
//!
//! The same functions back the public [`crate::salt_assets`] module (available
//! without the `site` feature), [`ViewEngine`](crate::ViewEngine), and the
//! static build, so every path yields the identical bundle.

use std::collections::{BTreeMap, BTreeSet};

use insular_core::Value;

mod bundle;
mod hash;
mod inject;
mod mount;
#[cfg(all(test, feature = "site"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod usage;
mod usage_collect;

pub use self::bundle::{bundle_name, generate_bundle};
pub use self::inject::{inject_salt_script, inject_salt_script_nodes};
pub use self::usage::SaltUsage;
pub use self::usage_collect::{collect_usage, collect_usage_from_nodes};
