//! Rewrite generated island-module runtime imports to direct module files.
//!
//! Generated views, TSX modules and island scripts import a handful of symbols
//! from `@insular/runtime`. Removing the shared barrel from those modules lets
//! the browser load only the runtime modules a page actually uses, while the
//! `@insular/runtime` import map entry and the full `runtime.js` barrel stay
//! available for host-rendered pages, gallery previews and fallback imports.

mod map;
mod rewrite;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;

pub(crate) use rewrite::rewrite_runtime_imports;
