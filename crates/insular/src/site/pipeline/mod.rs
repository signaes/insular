//! Build pipeline subsystems.
//!
//! `Site::build` orchestrates the pipeline by delegating to the modules below.
//! Each module is responsible for one phase of the build and returns both its
//! products and any diagnostics it produces.

pub mod render;
