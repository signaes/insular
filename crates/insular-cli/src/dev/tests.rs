#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::build::initial_build;
use super::handlers::{
    dev_event_to_sse, guess_mime, inject_overlay_script, overlay_script_handler, sse_handler,
    static_handler,
};
use super::*;
use axum::body::Body;
use axum::response::sse::{Event, Sse};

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
async fn dev_event_to_sse_serializes_error_event() {
    let text = serialize_event(dev_event_to_sse(DevEvent::Error("bad build".to_string()))).await;
    assert!(text.contains("event: error"), "{text}");
    assert!(text.contains("data: bad build"), "{text}");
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

fn test_state(dir: &Path) -> Arc<RwLock<DevState>> {
    Arc::new(RwLock::new(DevState {
        dir: dir.to_path_buf(),
        out: dir.join("dist"),
        last_error: None,
    }))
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
        dir: dir.clone(),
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
async fn build_and_initial_build_cover_success_and_failures() {
    let dir = temp_site("build");
    let report = super::build::build(&dir, &dir.join("dist")).await.unwrap();
    assert_eq!(report.pages, 1);
    assert!(dir.join("dist/index.html").is_file());

    let other_out = temp_site("other-out").join("dist");
    let err = super::build::build(&dir, &other_out).await.unwrap_err();
    assert!(err.to_string().contains("outside the site root"));

    let bad = temp_site("bad-build");
    std::fs::write(bad.join("pages/bad.html"), "<div :else></div>").unwrap();
    let err = super::build::build(&bad, &bad.join("dist"))
        .await
        .unwrap_err();
    assert!(err.to_string().contains(':'));

    let state = test_state(&dir);
    initial_build(&state, Output::Text).await.unwrap();
    assert!(state.read().await.last_error.is_none());

    let broken = temp_site("broken-initial");
    std::fs::write(broken.join("insular.json"), "not json").unwrap();
    let state = test_state(&broken);
    let err = initial_build(&state, Output::Text).await.unwrap_err();
    assert!(!err.to_string().is_empty());
    assert!(state.read().await.last_error.is_some());

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&bad);
    let _ = std::fs::remove_dir_all(&broken);
    let _ = std::fs::remove_dir_all(other_out.parent().unwrap());
}

fn fail_watcher(
    _tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<notify::RecommendedWatcher> {
    Err(notify::Error::generic("boom"))
}

fn closed_channel_watcher(
    _tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<notify::RecommendedWatcher> {
    notify::recommended_watcher(|_res| {})
}

#[tokio::test]
async fn watch_loop_with_reports_watcher_error() {
    let dir = temp_site("watch-error");
    let state = test_state(&dir);
    let (tx, _rx) = broadcast::channel(4);
    let code = super::watch::watch_loop_with(state, tx, fail_watcher).await;
    assert_eq!(code, ExitCode::FAILURE);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn watch_loop_with_returns_success_when_channel_closes() {
    let dir = temp_site("watch-closed");
    let state = test_state(&dir);
    let (tx, _rx) = broadcast::channel(4);
    let code = super::watch::watch_loop_with(state, tx, closed_channel_watcher).await;
    assert_eq!(code, ExitCode::SUCCESS);
    let _ = std::fs::remove_dir_all(&dir);
}

fn modify_event() -> notify::Event {
    notify::Event::new(notify::EventKind::Modify(notify::event::ModifyKind::Any))
}

#[tokio::test]
async fn process_watch_event_covers_all_branches() {
    use tokio::time::{Duration, Instant};

    let dir = temp_site("process");
    let state = test_state(&dir);
    let (tx, mut rx) = broadcast::channel(8);
    let mut last_build = Instant::now() - Duration::from_secs(1);

    super::watch::process_watch_event(
        Err(notify::Error::generic("bad")),
        &state,
        &tx,
        &mut last_build,
    )
    .await;
    super::watch::process_watch_event(
        Ok(notify::Event::new(notify::EventKind::Any)),
        &state,
        &tx,
        &mut last_build,
    )
    .await;
    let mut throttled = Instant::now();
    super::watch::process_watch_event(Ok(modify_event()), &state, &tx, &mut throttled).await;
    assert!(rx.try_recv().is_err());

    let mut fresh = Instant::now() - Duration::from_secs(1);
    super::watch::process_watch_event(Ok(modify_event()), &state, &tx, &mut fresh).await;
    assert!(matches!(rx.recv().await.unwrap(), DevEvent::Clear));
    assert!(matches!(rx.recv().await.unwrap(), DevEvent::Reload));
    assert!(state.read().await.last_error.is_none());

    let broken = temp_site("process-broken");
    std::fs::write(broken.join("insular.json"), "not json").unwrap();
    let broken_state = test_state(&broken);
    let (tx2, mut rx2) = broadcast::channel(8);
    let mut fresh = Instant::now() - Duration::from_secs(1);
    super::watch::process_watch_event(Ok(modify_event()), &broken_state, &tx2, &mut fresh).await;
    assert!(matches!(rx2.recv().await.unwrap(), DevEvent::Error(_)));
    assert!(broken_state.read().await.last_error.is_some());

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&broken);
}

#[tokio::test]
async fn watch_loop_rebuilds_on_file_change() {
    use tokio::time::{Duration, timeout};

    let dir = temp_site("watch-real");
    let state = test_state(&dir);
    let (tx, mut rx) = broadcast::channel(8);
    let loop_state = state.clone();
    let loop_tx = tx.clone();
    let handle = tokio::spawn(async move {
        super::watch::watch_loop_with(loop_state, loop_tx, super::watch::make_watcher).await;
    });

    tokio::time::sleep(Duration::from_millis(400)).await;
    std::fs::write(dir.join("pages/index.html"), "<h1>Changed</h1>").unwrap();

    let event = timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(event, DevEvent::Clear | DevEvent::Reload));
    handle.abort();
    let _ = std::fs::remove_dir_all(&dir);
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
