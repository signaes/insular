//! Binary entry point for the `insular-lsp` language server.

#![deny(missing_docs)]

#[tokio::main]
async fn main() {
    insular_lsp::run().await;
}
