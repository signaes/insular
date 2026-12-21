//! A zero-dependency JSON encoder and decoder for [`crate::Value`].
//!
//! Output is compact and deterministic: object keys are emitted in sorted
//! order because [`crate::Value::Map`] uses a [`std::collections::BTreeMap`].

mod encode;
mod error;
mod parser;

#[cfg(test)]
mod tests;

pub use self::encode::encode;
pub use self::error::JsonError;
pub use self::parser::decode;
