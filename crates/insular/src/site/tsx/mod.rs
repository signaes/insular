//! TSX component compilation for the site pipeline.

mod authoring;
mod client_imports;
pub(crate) mod document;
mod email;
mod eval;
mod import_scanner;
mod lower;
mod manifest;
mod pipeline;
mod resolution;
mod template;
mod typecheck;

pub use self::authoring::write_authoring_types;
pub(crate) use self::client_imports::{
    ClientImports, compile_html_client_module, relative_url, rewrite_client_imports,
};
pub(crate) use self::document::{
    DocumentKind, ModuleKind, error_to_diagnostic, lower_layout, lower_page, module_kind_for_path,
};
pub use self::email::{CompiledEmailTsx, compile_email_tsx};
pub use self::eval::{TransitionOutcome, evaluate_state_spec, evaluate_transition};
pub use self::lower::{TsxError, json_import_types, lower_tsx};
pub use self::manifest::{
    DiscoveredComponent, PropSpec, StateSpec, TsxComponentManifest, TsxEventSpec, TsxValue,
    discover_tsx_components, extract_manifest, manifest_json,
};
pub(crate) use self::pipeline::compile_components_in_site;
pub(crate) use self::pipeline::is_versioned_tsx_source;
pub use self::pipeline::{
    CompiledComponent, compile_components, compile_to_dir, components_json, island_module,
    island_module_with_features,
};
pub use self::template::lower_template;
pub(crate) use self::typecheck::typecheck_document_source;
pub use self::typecheck::{typecheck_components, typecheck_source};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod document_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod binding_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod motion_tests;
