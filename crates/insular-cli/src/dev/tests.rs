#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::handlers::{
    OVERLAY_SCRIPT, dev_event_to_sse, guess_mime, inject_overlay_script, overlay_script_handler,
    sse_handler, static_handler,
};
use super::*;
use axum::body::Body;
use axum::response::sse::{Event, Sse};

#[test]
fn overlay_script_listens_for_build_error_without_showing_transport_errors() {
    let build_error_lines: Vec<&str> = OVERLAY_SCRIPT
        .lines()
        .filter(|line| line.contains("addEventListener('build-error'"))
        .collect();
    assert_eq!(build_error_lines.len(), 1, "{OVERLAY_SCRIPT}");
    assert!(
        build_error_lines[0].contains("e => showError(e.data)"),
        "{OVERLAY_SCRIPT}"
    );

    let error_lines: Vec<&str> = OVERLAY_SCRIPT
        .lines()
        .filter(|line| line.contains("addEventListener('error'"))
        .collect();
    assert_eq!(error_lines.len(), 1, "{OVERLAY_SCRIPT}");
    assert!(!error_lines[0].contains("showError"), "{OVERLAY_SCRIPT}");
}

#[test]
fn overlay_script_show_error_ignores_missing_and_non_string_payloads() {
    assert!(
        OVERLAY_SCRIPT.contains("if (typeof message !== 'string' || message.length === 0) return;"),
        "{OVERLAY_SCRIPT}"
    );
}

#[tokio::test]
async fn dev_handler_renders_hostile_build_error_as_text() {
    let payload = r#"<img src=x onerror="window.__overlayXss = true">"#;
    let sse = serialize_event(dev_event_to_sse(DevEvent::Error(payload.to_string()))).await;
    assert!(sse.contains("event: build-error"), "{sse}");
    assert!(sse.contains(payload), "{sse}");
    assert!(
        OVERLAY_SCRIPT.contains("heading.textContent = 'Build error';"),
        "{OVERLAY_SCRIPT}"
    );
    assert!(
        OVERLAY_SCRIPT.contains("body.textContent = message;"),
        "{OVERLAY_SCRIPT}"
    );
    assert!(
        !OVERLAY_SCRIPT.contains("innerHTML"),
        "build errors must never be assigned through innerHTML: {OVERLAY_SCRIPT}"
    );
}

#[test]
fn overlay_script_clears_the_overlay_on_clear() {
    assert!(
        OVERLAY_SCRIPT.contains("source.addEventListener('clear', hideError);"),
        "{OVERLAY_SCRIPT}"
    );
}

#[test]
fn inject_overlay_script_inserts_before_closing_body() {
    let mut html = "<html><body></body></html>".to_string();
    inject_overlay_script(&mut html);
    assert_eq!(
        html,
        "<html><body><script src=\"/__insular_overlay__\"></script></body></html>"
    );
}

#[test]
fn inject_overlay_script_appends_when_body_missing() {
    let mut html = "<html></html>".to_string();
    inject_overlay_script(&mut html);
    assert_eq!(
        html,
        "<html></html><script src=\"/__insular_overlay__\"></script>"
    );
}

#[test]
fn inject_overlay_script_uses_last_body_tag() {
    let mut html = "<body></body><body></body></html>".to_string();
    inject_overlay_script(&mut html);
    assert_eq!(
        html,
        "<body></body><body><script src=\"/__insular_overlay__\"></script></body></html>"
    );
}

#[test]
fn guess_mime_maps_common_extensions() {
    assert_eq!(guess_mime(Path::new("index.html")), "text/html");
    assert_eq!(guess_mime(Path::new("page.htm")), "text/html");
    assert_eq!(guess_mime(Path::new("style.css")), "text/css");
    assert_eq!(guess_mime(Path::new("app.js")), "application/javascript");
    assert_eq!(guess_mime(Path::new("data.json")), "application/json");
    assert_eq!(guess_mime(Path::new("image.png")), "image/png");
    assert_eq!(guess_mime(Path::new("image.jpg")), "image/jpeg");
    assert_eq!(guess_mime(Path::new("image.jpeg")), "image/jpeg");
    assert_eq!(guess_mime(Path::new("icon.svg")), "image/svg+xml");
    assert_eq!(guess_mime(Path::new("favicon.ico")), "image/x-icon");
    assert_eq!(
        guess_mime(Path::new("archive.zip")),
        "application/octet-stream"
    );
}

#[tokio::test]
async fn dev_event_to_sse_serializes_reload_event() {
    let text = serialize_event(dev_event_to_sse(DevEvent::Reload)).await;
    assert!(text.contains("event: reload"), "{text}");
}

#[tokio::test]
async fn dev_event_to_sse_serializes_build_error_event() {
    let text = serialize_event(dev_event_to_sse(DevEvent::Error("bad build".to_string()))).await;
    assert!(text.contains("event: build-error"), "{text}");
    assert!(text.contains("data: bad build"), "{text}");
    assert!(!text.contains("event: error"), "{text}");
}

#[tokio::test]
async fn dev_event_to_sse_serializes_clear_event() {
    let text = serialize_event(dev_event_to_sse(DevEvent::Clear)).await;
    assert!(text.contains("event: clear"), "{text}");
}

async fn serialize_event(event: Event) -> String {
    use axum::response::IntoResponse;
    use futures_util::stream;

    let sse = Sse::new(stream::iter(vec![Ok::<_, std::convert::Infallible>(event)]));
    let response = sse.into_response();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

static TEST_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn temp_site(name: &str) -> std::path::PathBuf {
    let n = TEST_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-dev-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("insular.json"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("pages")).unwrap();
    std::fs::write(dir.join("pages/index.html"), "<h1>Hi</h1>").unwrap();
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    std::fs::write(
        dir.join("layouts/base.html"),
        "<html><body><slot></slot></body></html>",
    )
    .unwrap();
    dir
}

#[tokio::test]
async fn static_handler_serves_html_css_and_not_found() {
    use axum::body::to_bytes;
    use axum::extract::State;
    use axum::http::{Request, StatusCode};

    let dir = temp_site("static");
    let out = dir.join("dist");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("index.html"), "<html><body>Hi</body></html>").unwrap();
    std::fs::write(out.join("style.css"), "body {}").unwrap();
    let state = Arc::new(RwLock::new(DevState {
        out: out.clone(),
        last_error: None,
    }));

    let request = Request::builder().uri("/").body(Body::empty()).unwrap();
    let response = static_handler(State(state.clone()), request).await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let html = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(html.contains("/__insular_overlay__"));

    let request = Request::builder()
        .uri("/style.css")
        .body(Body::empty())
        .unwrap();
    let response = static_handler(State(state.clone()), request).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers().get("content-type").unwrap(), "text/css");
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(bytes.as_ref(), b"body {}");

    let request = Request::builder()
        .uri("/missing")
        .body(Body::empty())
        .unwrap();
    let response = static_handler(State(state), request).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn overlay_and_sse_handlers_emit_responses() {
    use axum::body::to_bytes;
    use axum::extract::Extension;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use futures_util::StreamExt as _;
    use tokio::time::{Duration, timeout};

    let response = overlay_script_handler().await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let script = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(script.contains("EventSource"));

    let (tx, _rx) = broadcast::channel::<DevEvent>(4);
    let response = sse_handler(Extension(tx.clone())).await.into_response();
    assert_eq!(response.status(), StatusCode::OK);
    let mut stream = response.into_body().into_data_stream();
    let _ = tx.send(DevEvent::Reload);
    let frame = timeout(Duration::from_secs(1), stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let text = String::from_utf8(frame.to_vec()).unwrap();
    assert!(text.contains("event: reload"), "{text}");
}

#[tokio::test]
async fn pump_events_rebuilds_on_file_change() {
    use tokio::time::{Duration, timeout};

    let dir = temp_site("pump-real");
    let watch = insular::dev::watch(&dir, DevOptions::default())
        .await
        .unwrap();
    let state = Arc::new(RwLock::new(DevState {
        out: dir.join("dist"),
        last_error: None,
    }));
    let (tx, mut rx) = broadcast::channel(8);
    let handle = tokio::spawn(pump_events(watch, state, tx));

    tokio::time::sleep(Duration::from_millis(400)).await;
    std::fs::write(dir.join("pages/index.html"), "<h1>Changed</h1>").unwrap();

    let event = timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(event, DevEvent::Clear | DevEvent::Reload));
    handle.abort();
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn pump_events_returns_success_when_watch_ends() {
    let dir = temp_site("pump-end");
    let mut watch = insular::dev::watch(&dir, DevOptions::default())
        .await
        .unwrap();
    watch.shutdown().await;
    let state = Arc::new(RwLock::new(DevState {
        out: dir.join("dist"),
        last_error: None,
    }));
    let (tx, _rx) = broadcast::channel(4);
    assert_eq!(pump_events(watch, state, tx).await, ExitCode::SUCCESS);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn handle_event_covers_built_and_failed() {
    let dir = temp_site("handle-event");
    let state = Arc::new(RwLock::new(DevState {
        out: dir.join("dist"),
        last_error: Some("old".to_string()),
    }));
    let (tx, mut rx) = broadcast::channel(8);

    handle_event(
        BuildEvent::Built(BuildReport {
            pages: 2,
            assets: 1,
            islands: 0,
            out: dir.join("dist"),
        }),
        &state,
        &tx,
    )
    .await;
    assert!(matches!(rx.recv().await.unwrap(), DevEvent::Clear));
    assert!(matches!(rx.recv().await.unwrap(), DevEvent::Reload));
    assert!(state.read().await.last_error.is_none());

    let broken = temp_site("handle-failed");
    std::fs::write(broken.join("insular.json"), "not json").unwrap();
    let failure = match insular::dev::watch(&broken, DevOptions::default()).await {
        Err(DevError::Build(failure)) => failure,
        _ => panic!("expected an initial build failure"),
    };
    handle_event(BuildEvent::Failed(failure), &state, &tx).await;
    assert!(matches!(rx.recv().await.unwrap(), DevEvent::Error(_)));
    assert!(state.read().await.last_error.is_some());

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&broken);
}

#[test]
fn report_watch_error_covers_watcher_error() {
    assert_eq!(
        report_watch_error(DevError::Watcher("boom".to_string()), Output::Text),
        ExitCode::FAILURE
    );
}

fn fail_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    Err(std::io::Error::other("boom"))
}

#[test]
fn run_with_runtime_reports_runtime_error() {
    assert_eq!(
        run_with_runtime(Path::new("."), 0, false, true, Output::Text, fail_runtime),
        ExitCode::FAILURE
    );
}

#[tokio::test]
async fn finish_server_reports_ok_and_error() {
    assert_eq!(
        finish_server(Box::pin(async { Ok(()) }), Output::Text).await,
        ExitCode::SUCCESS
    );
    assert_eq!(
        finish_server(
            Box::pin(async { Err(std::io::Error::other("boom")) }),
            Output::Text
        )
        .await,
        ExitCode::FAILURE
    );
}

#[test]
fn maybe_open_covers_open_and_error_paths() {
    assert_eq!(browser_command(), browser_command());
    maybe_open(false, "http://127.0.0.1:1/", "insular-command-missing");
    maybe_open(true, "http://127.0.0.1:1/", "insular-command-missing");
    maybe_open(true, "http://127.0.0.1:1/", "true");
}

#[tokio::test]
async fn run_async_starts_and_reports_initial_build_error() {
    use tokio::time::Duration;

    let dir = temp_site("run-async");
    let handle = tokio::spawn(async move { run_async(&dir, 0, false, false, Output::Text).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    handle.abort();
    let _ = handle.await;

    let missing = temp_site("run-async-missing");
    std::fs::write(missing.join("insular.json"), "not json").unwrap();
    assert_eq!(
        run_async(&missing, 0, false, false, Output::Text).await,
        ExitCode::FAILURE
    );

    let bind_dir = temp_site("run-bind-error");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    assert_eq!(
        run_async(&bind_dir, port, false, false, Output::Text).await,
        ExitCode::FAILURE
    );
    drop(listener);
    let _ = std::fs::remove_dir_all(&missing);
    let _ = std::fs::remove_dir_all(&bind_dir);
}

#[tokio::test]
async fn run_async_no_serve_builds_and_watches_without_binding_a_port() {
    use tokio::time::Duration;

    let dir = temp_site("no-serve");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let run_dir = dir.clone();
    let handle =
        tokio::spawn(async move { run_async(&run_dir, port, false, true, Output::Text).await });

    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !handle.is_finished(),
        "no-serve must keep watching instead of binding the port"
    );
    assert!(dir.join("dist/index.html").is_file());

    handle.abort();
    let _ = handle.await;
    drop(listener);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_reports_initial_build_error() {
    let missing = temp_site("run-error");
    std::fs::write(missing.join("insular.json"), "not json").unwrap();
    assert_eq!(
        run(&missing, 0, false, false, Output::Text),
        ExitCode::FAILURE
    );
    let _ = std::fs::remove_dir_all(&missing);
}
