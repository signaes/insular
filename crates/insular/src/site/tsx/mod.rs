//! TSX component compilation for the site pipeline.

mod lower;
mod manifest;

pub use self::lower::{TsxError, lower_tsx};
pub use self::manifest::{
    DiscoveredComponent, PropSpec, StateSpec, TsxComponentManifest, TsxValue,
    discover_tsx_components, extract_manifest, manifest_json,
};

#[cfg(test)]
mod tests;
