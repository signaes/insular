//! Tests for the LSP backend lifecycle and request handlers.

use super::*;
use lsp_types::{
    CompletionParams, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, GotoDefinitionParams, HoverParams, InitializeParams,
    InitializedParams, PartialResultParams, Position, TextDocumentContentChangeEvent,
    TextDocumentIdentifier, TextDocumentItem, TextDocumentPositionParams,
    VersionedTextDocumentIdentifier, WorkDoneProgressParams,
};

fn position_params(uri: Url, position: Position) -> TextDocumentPositionParams {
    TextDocumentPositionParams {
        text_document: TextDocumentIdentifier { uri },
        position,
    }
}

#[test]
fn backend_starts_with_empty_documents() {
    let (service, _) = LspService::new(Backend::new);
    let backend = service.inner();
    assert!(backend.documents.blocking_read().is_empty());
}

#[test]
fn runtime_error_preserves_kind_and_context() {
    let err = runtime_error(std::io::Error::other("thread limit"));
    assert_eq!(err.kind(), std::io::ErrorKind::Other);
    assert_eq!(err.to_string(), "cannot create tokio runtime: thread limit");
}

#[tokio::test]
async fn lifecycle_methods_report_capabilities() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();

    let init = backend
        .initialize(InitializeParams::default())
        .await
        .unwrap();
    assert!(init.capabilities.definition_provider.is_some());
    assert!(init.capabilities.hover_provider.is_some());
    assert!(init.capabilities.completion_provider.is_some());
    assert!(init.capabilities.text_document_sync.is_some());

    backend.initialized(InitializedParams {}).await;
    backend.shutdown().await.unwrap();
}

#[tokio::test]
async fn did_open_stores_document_and_handles_non_file_uri() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let uri = Url::parse("untitled:scratch").unwrap();

    backend
        .did_open(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: uri.clone(),
                language_id: "html".to_string(),
                version: 1,
                text: "<div></div>".to_string(),
            },
        })
        .await;

    assert_eq!(
        backend.documents.read().await.get(&uri).map(String::as_str),
        Some("<div></div>")
    );
}

#[tokio::test]
async fn did_change_applies_last_change_and_ignores_empty_batch() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let uri = Url::parse("file:///tmp/site/pages/index.html").unwrap();
    backend
        .documents
        .write()
        .await
        .insert(uri.clone(), "<div></div>".to_string());

    backend
        .did_change(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 2,
            },
            content_changes: vec![],
        })
        .await;
    assert_eq!(
        backend.documents.read().await.get(&uri).map(String::as_str),
        Some("<div></div>")
    );

    backend
        .did_change(DidChangeTextDocumentParams {
            text_document: VersionedTextDocumentIdentifier {
                uri: uri.clone(),
                version: 3,
            },
            content_changes: vec![
                TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: "<p>first</p>".to_string(),
                },
                TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: "<p>last</p>".to_string(),
                },
            ],
        })
        .await;
    assert_eq!(
        backend.documents.read().await.get(&uri).map(String::as_str),
        Some("<p>last</p>")
    );
}

#[tokio::test]
async fn did_close_removes_document() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let uri = Url::parse("file:///tmp/site/pages/index.html").unwrap();
    backend
        .documents
        .write()
        .await
        .insert(uri.clone(), "<div></div>".to_string());

    backend
        .did_close(DidCloseTextDocumentParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
        })
        .await;

    assert!(backend.documents.read().await.get(&uri).is_none());
}

#[tokio::test]
async fn publish_diagnostics_ignores_unknown_document() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let uri = Url::parse("file:///tmp/site/pages/index.html").unwrap();

    backend.publish_diagnostics(&uri).await;

    assert!(backend.documents.read().await.is_empty());
}

#[tokio::test]
async fn goto_definition_handles_present_and_missing_documents() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let file_uri = Url::parse("file:///tmp/site/pages/index.html").unwrap();
    let non_file_uri = Url::parse("untitled:scratch").unwrap();
    backend
        .documents
        .write()
        .await
        .insert(file_uri.clone(), "<div></div>".to_string());
    backend
        .documents
        .write()
        .await
        .insert(non_file_uri.clone(), "<div></div>".to_string());

    for uri in [&file_uri, &non_file_uri] {
        let result = backend
            .goto_definition(GotoDefinitionParams {
                text_document_position_params: position_params(uri.clone(), Position::new(0, 2)),
                work_done_progress_params: WorkDoneProgressParams::default(),
                partial_result_params: PartialResultParams::default(),
            })
            .await
            .unwrap();
        assert_eq!(result, None);
    }

    let missing = backend
        .goto_definition(GotoDefinitionParams {
            text_document_position_params: position_params(
                Url::parse("file:///tmp/missing.html").unwrap(),
                Position::new(0, 0),
            ),
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
        })
        .await
        .unwrap();
    assert_eq!(missing, None);
}

#[tokio::test]
async fn completion_handles_present_and_missing_documents() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let file_uri = Url::parse("file:///tmp/site/pages/index.html").unwrap();
    let non_file_uri = Url::parse("untitled:scratch").unwrap();
    backend
        .documents
        .write()
        .await
        .insert(file_uri.clone(), "<div ></div>".to_string());
    backend
        .documents
        .write()
        .await
        .insert(non_file_uri.clone(), "<div ></div>".to_string());

    for uri in [&file_uri, &non_file_uri] {
        let result = backend
            .completion(CompletionParams {
                text_document_position: position_params(uri.clone(), Position::new(0, 5)),
                work_done_progress_params: WorkDoneProgressParams::default(),
                partial_result_params: PartialResultParams::default(),
                context: None,
            })
            .await
            .unwrap();
        let json = serde_json::to_value(result).unwrap();
        assert!(
            json.as_array()
                .unwrap()
                .iter()
                .any(|item| item["label"] == ":if"),
            "uri {uri}"
        );
    }

    let missing = backend
        .completion(CompletionParams {
            text_document_position: position_params(
                Url::parse("file:///tmp/missing.html").unwrap(),
                Position::new(0, 0),
            ),
            work_done_progress_params: WorkDoneProgressParams::default(),
            partial_result_params: PartialResultParams::default(),
            context: None,
        })
        .await
        .unwrap();
    assert_eq!(missing, None);
}

#[tokio::test]
async fn hover_handles_present_and_missing_documents() {
    let (service, _socket) = LspService::new(Backend::new);
    let backend = service.inner();
    let uri = Url::parse("file:///tmp/site/pages/index.html").unwrap();
    backend
        .documents
        .write()
        .await
        .insert(uri.clone(), r#"<div :if="show">"#.to_string());

    let hover = backend
        .hover(HoverParams {
            text_document_position_params: position_params(uri, Position::new(0, 6)),
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert!(hover.is_some());

    let missing = backend
        .hover(HoverParams {
            text_document_position_params: position_params(
                Url::parse("file:///tmp/missing.html").unwrap(),
                Position::new(0, 0),
            ),
            work_done_progress_params: WorkDoneProgressParams::default(),
        })
        .await
        .unwrap();
    assert_eq!(missing, None);
}
