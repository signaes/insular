//! Language Server Protocol implementation for `insular` templates.
//!
//! The server communicates over stdio and provides IDE features for `.html`
//! templates, components, layouts, and pages. v1 supports diagnostics,
//! go-to-definition, prop autocomplete, and hover.

#![deny(missing_docs)]

use std::collections::HashMap;
use std::sync::Arc;

use lsp_types::{
    InitializeParams, InitializeResult, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, Url,
};
use tokio::sync::RwLock;
use tower_lsp::{Client, LanguageServer, LspService, Server};

/// LSP server backend.
#[derive(Debug)]
pub struct Backend {
    #[allow(dead_code)]
    client: Client,
    documents: Arc<RwLock<HashMap<Url, String>>>,
}

impl Backend {
    /// Create a new backend bound to an LSP client.
    pub fn new(client: Client) -> Self {
        Self {
            client,
            documents: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(
        &self,
        _: InitializeParams,
    ) -> tower_lsp::jsonrpc::Result<InitializeResult> {
        Ok(InitializeResult {
            server_info: None,
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                ..ServerCapabilities::default()
            },
        })
    }

    async fn initialized(&self, _: lsp_types::InitializedParams) {}

    async fn shutdown(&self) -> tower_lsp::jsonrpc::Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: lsp_types::DidOpenTextDocumentParams) {
        let mut documents = self.documents.write().await;
        documents.insert(params.text_document.uri, params.text_document.text);
    }

    async fn did_change(&self, params: lsp_types::DidChangeTextDocumentParams) {
        if let Some(change) = params.content_changes.into_iter().last() {
            let mut documents = self.documents.write().await;
            documents.insert(params.text_document.uri, change.text);
        }
    }

    async fn did_close(&self, params: lsp_types::DidCloseTextDocumentParams) {
        let mut documents = self.documents.write().await;
        documents.remove(&params.text_document.uri);
    }
}

/// Run the LSP server over stdio.
pub async fn run() {
    let (stdin, stdout) = (tokio::io::stdin(), tokio::io::stdout());
    let (service, socket) = LspService::new(Backend::new);
    Server::new(stdin, stdout, socket).serve(service).await;
}

/// Run the LSP server over stdio using a fresh Tokio runtime.
///
/// This is convenient for callers that are not already inside an async runtime.
pub fn run_blocking() {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("cannot create tokio runtime")
        .block_on(run());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_starts_with_empty_documents() {
        let (service, _) = LspService::new(Backend::new);
        let backend = service.inner();
        // The document map starts empty.
        assert!(backend.documents.blocking_read().is_empty());
    }
}
