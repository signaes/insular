//! Language Server Protocol implementation for `insular` templates.
//!
//! The server communicates over stdio and provides IDE features for `.html`
//! templates, components, layouts, and pages. v1 supports diagnostics,
//! go-to-definition, prop autocomplete, and hover.

#![deny(missing_docs)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use lsp_types::{
    CompletionOptions, CompletionParams, CompletionResponse, GotoDefinitionParams,
    GotoDefinitionResponse, Hover, HoverParams, HoverProviderCapability, InitializeParams,
    InitializeResult, ServerCapabilities, TextDocumentSyncCapability, TextDocumentSyncKind, Url,
};
use tokio::sync::RwLock;
use tower_lsp::{Client, LanguageServer, LspService, Server};

mod completion;
mod diagnostics;
mod goto;
mod hover;

/// LSP server backend.
#[derive(Debug)]
pub struct Backend {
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

    /// Analyze a document and publish diagnostics to the client.
    async fn publish_diagnostics(&self, uri: &Url) {
        let documents = self.documents.read().await;
        let Some(source) = documents.get(uri) else {
            return;
        };

        let path = uri.to_file_path().unwrap_or_else(|_| PathBuf::new());
        let diagnostics = diagnostics::analyze_document(source, &path)
            .iter()
            .map(diagnostics::to_lsp_diagnostic)
            .collect();

        self.client
            .publish_diagnostics(uri.clone(), diagnostics, None)
            .await;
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
                definition_provider: Some(lsp_types::OneOf::Left(true)),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![" ".to_string(), "<".to_string()]),
                    ..CompletionOptions::default()
                }),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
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
        documents.insert(params.text_document.uri.clone(), params.text_document.text);
        drop(documents);
        self.publish_diagnostics(&params.text_document.uri).await;
    }

    async fn did_change(&self, params: lsp_types::DidChangeTextDocumentParams) {
        if let Some(change) = params.content_changes.into_iter().last() {
            let mut documents = self.documents.write().await;
            documents.insert(params.text_document.uri.clone(), change.text);
            drop(documents);
            self.publish_diagnostics(&params.text_document.uri).await;
        }
    }

    async fn did_close(&self, params: lsp_types::DidCloseTextDocumentParams) {
        let mut documents = self.documents.write().await;
        documents.remove(&params.text_document.uri);
        self.client
            .publish_diagnostics(params.text_document.uri, Vec::new(), None)
            .await;
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> tower_lsp::jsonrpc::Result<Option<GotoDefinitionResponse>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let documents = self.documents.read().await;
        let Some(source) = documents.get(uri) else {
            return Ok(None);
        };

        let path = uri.to_file_path().unwrap_or_else(|_| PathBuf::new());
        let result = goto::find_definition(source, &path, position);
        Ok(result)
    }

    async fn completion(
        &self,
        params: CompletionParams,
    ) -> tower_lsp::jsonrpc::Result<Option<CompletionResponse>> {
        let uri = &params.text_document_position.text_document.uri;
        let position = params.text_document_position.position;
        let documents = self.documents.read().await;
        let Some(source) = documents.get(uri) else {
            return Ok(None);
        };

        let path = uri.to_file_path().unwrap_or_else(|_| PathBuf::new());
        let items = completion::provide_completions(source, &path, position);
        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn hover(&self, params: HoverParams) -> tower_lsp::jsonrpc::Result<Option<Hover>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let position = params.text_document_position_params.position;
        let documents = self.documents.read().await;
        let Some(source) = documents.get(uri) else {
            return Ok(None);
        };

        let result = hover::hover_at(source, position);
        Ok(result)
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
        assert!(backend.documents.blocking_read().is_empty());
    }
}
