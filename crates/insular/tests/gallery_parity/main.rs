//! Parity tests for gallery components.
//!
//! Every component under `examples/gallery/components` is rendered both by the
//! interpreter and by its generated builder; the two outputs must match
//! byte-for-byte.

pub mod helpers;
pub mod nested;
pub mod shadcn;
pub mod top_level;

insular::components!("../../examples/gallery/components" as gallery);
