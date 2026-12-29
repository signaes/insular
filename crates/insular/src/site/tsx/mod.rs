//! TSX component compilation for the site pipeline.

mod lower;

pub use self::lower::{TsxError, lower_tsx};

#[cfg(test)]
mod tests;
