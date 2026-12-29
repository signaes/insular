//! TSX component compilation for the site pipeline.

mod lower;
mod manifest;
mod pipeline;

pub use self::lower::{TsxError, lower_tsx};
pub use self::manifest::{
    DiscoveredComponent, PropSpec, StateSpec, TsxComponentManifest, TsxValue,
    discover_tsx_components, extract_manifest, manifest_json,
};
pub use self::pipeline::{CompiledComponent, compile_components, compile_to_dir, components_json};

#[cfg(test)]
mod tests;
