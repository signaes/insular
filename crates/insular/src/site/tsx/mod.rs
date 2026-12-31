//! TSX component compilation for the site pipeline.

mod authoring;
mod lower;
mod manifest;
mod pipeline;
mod template;

pub use self::authoring::write_authoring_types;
pub use self::lower::{TsxError, json_import_types, lower_tsx};
pub use self::manifest::{
    DiscoveredComponent, PropSpec, StateSpec, TsxComponentManifest, TsxValue,
    discover_tsx_components, extract_manifest, manifest_json,
};
pub(crate) use self::pipeline::is_versioned_tsx_source;
pub use self::pipeline::{
    CompiledComponent, compile_components, compile_to_dir, components_json, island_module,
};
pub use self::template::lower_template;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod binding_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod motion_tests;
