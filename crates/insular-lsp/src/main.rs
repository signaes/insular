//! Binary entry point for the `insular-lsp` language server.

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::unwrap_used, clippy::expect_used)]

fn main() -> std::io::Result<()> {
    insular_lsp::run_blocking()
}
