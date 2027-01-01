use super::*;
use crate::gallery::assets::{collect_self_island_assets, plan_island_assets};
use crate::gallery::component::{inject_salt_script, insert_diagnostics};
use crate::gallery::handlers::{
    bridge_handler, css_handler, index_handler, overlay_script_handler, raw_handler, sse_handler,
};
use crate::gallery::util::{
    escape_href_path, escape_inline_script, forbidden_response, html_escape, not_found_response,
};
use axum::body::to_bytes;
use axum::extract::Extension;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use futures_util::StreamExt as _;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn util_responses_and_escaping() {
    assert_eq!(html_escape("<a & \"b\">"), "&lt;a &amp; &quot;b&quot;&gt;");
    assert_eq!(html_escape("it's"), "it&#39;s");
    assert_eq!(
        escape_href_path("a b&c\"d'e#f/g.html"),
        "a%20b%26c%22d%27e%23f/g.html"
    );
    assert_eq!(
        escape_href_path("café/x-y_z~1.html"),
        "caf%C3%A9/x-y_z~1.html"
    );
    assert_eq!(
        escape_inline_script("a</script>b<!--c"),
        "a<\\/script>b<\\!--c"
    );
    assert_eq!(escape_inline_script("</SCRIPT>"), "<\\/script>");
    assert_eq!(escape_inline_script("é"), "é");
    assert_eq!(forbidden_response().status(), StatusCode::FORBIDDEN);
    assert_eq!(not_found_response().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn handlers_cover_sse_empty_index_and_paths() {
    use tokio::time::{Duration, timeout};

    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let state = GalleryState::new(&dir);

    let response = index_handler(State(state.clone())).await;
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(
        String::from_utf8(body.to_vec())
            .unwrap()
            .contains("No components found.")
    );

    let response = raw_handler(State(state.clone()), AxumPath("/etc/passwd".to_string())).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = raw_handler(State(state.clone()), AxumPath("missing.html".to_string())).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    write_file(&dir.join("button.css"), "button {}");
    let response = css_handler(State(state.clone()), AxumPath("button.css".to_string())).await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = css_handler(State(state.clone()), AxumPath("missing.css".to_string())).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let response = css_handler(State(state.clone()), AxumPath("/etc/passwd".to_string())).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    write_file(&dir.join("bridge/partial.html"), "<p>partial</p>");
    let response = bridge_handler(State(state.clone()), AxumPath("partial.html".to_string())).await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = bridge_handler(State(state.clone()), AxumPath("missing.html".to_string())).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let response = bridge_handler(State(state.clone()), AxumPath("/etc/passwd".to_string())).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    let response = overlay_script_handler().await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(
        String::from_utf8(body.to_vec())
            .unwrap()
            .contains("EventSource")
    );

    let (tx, _rx) = tokio::sync::broadcast::channel::<GalleryEvent>(4);
    let response = sse_handler(Extension(tx.clone())).await.into_response();
    assert_eq!(response.status(), StatusCode::OK);
    let mut stream = response.into_body().into_data_stream();
    let _ = tx.send(GalleryEvent::Reload);
    let frame = timeout(Duration::from_secs(1), stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(
        String::from_utf8(frame.to_vec())
            .unwrap()
            .contains("reload")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn component_handler_covers_forbidden_parse_errors_salt_and_assets() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let state = GalleryState::new(&dir);

    let response = component_handler(
        State(state.clone()),
        AxumPath("/etc/passwd".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    write_file(&dir.join("bad.html"), "<div :else></div>");
    let response = component_handler(
        State(state.clone()),
        AxumPath("bad.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("Diagnostics"));
    assert!(text.contains(":else"));

    write_file(
        &dir.join("salt.html"),
        "<button data-insular-salt-click='{\"m\":[],\"f\":[],\"a\":[\"toggle\"]}'>Hi</button>",
    );
    let response = component_handler(
        State(state.clone()),
        AxumPath("salt.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert!(
        String::from_utf8(body.to_vec())
            .unwrap()
            .contains("<script type=\"module\">")
    );

    write_file(
        &dir.join("island/island.html"),
        "<button>{{ label }}</button>",
    );
    write_file(
        &dir.join("island/island.preview.json"),
        r#"{"label":"click"}"#,
    );
    write_file(
        &dir.join("island/island.js"),
        "export default { init: () => [{}, { tag: 'none' }] };\n",
    );
    write_file(&dir.join("island/island.css"), "button { color: red; }");
    let response = component_handler(
        State(state.clone()),
        AxumPath("island/island.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("/__gallery_islands/island.css"));
    let assets = state.assets.read().await;
    assert!(assets.contains_key("island.css"));
    assert!(assets.contains_key("island.js"));
    drop(assets);

    write_file(&dir.join("diag/diag.html"), "<button>Hi</button>");
    write_file(
        &dir.join("diag/diag.js"),
        "export default { init: () => [{}, { tag: 'none' }] };\n",
    );
    write_file(&dir.join("diag/diag.css"), "button {}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("diag/diag.css");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let response = component_handler(
        State(state.clone()),
        AxumPath("diag/diag.html".to_string()),
        Query(BTreeMap::new()),
    )
    .await;
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert!(text.contains("Diagnostics"));
    assert!(text.contains("cannot read"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join("diag/diag.css");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let mut html = "<html></html>".to_string();
    inject_salt_script(&mut html, "x</script>");
    assert!(html.contains("<\\/script>"));
    let mut html = "<html></html>".to_string();
    insert_diagnostics(&mut html, vec!["diag".to_string()]);
    assert!(html.ends_with("</pre></section>"));

    let _ = std::fs::remove_dir_all(&dir);
}

fn write_island_page(dir: &Path) {
    write_file(&dir.join("counter.html"), "<span>{{ count }}</span>");
    let source = "<link rel=\"insular-import\" href=\"./counter.html\"><div><counter :island=\"cart\"></counter></div>";
    let path = dir.join("page.html");
    write_file(&path, source);
}

fn parse_template(path: &Path) -> insular_core::Template {
    insular_core::Template::parse_file(path).unwrap()
}

#[test]
fn plan_island_assets_covers_success_and_failures() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    write_island_page(&dir);
    write_file(&dir.join("counter.css"), "span {}");
    write_file(&dir.join("counter.js"), "export const x = 1;");
    let template = parse_template(&dir.join("page.html"));
    let names = BTreeSet::from(["cart".to_string(), "missing".to_string()]);
    let (generated, siblings, diagnostics) = plan_island_assets(&template, &names);
    assert_eq!(generated.len(), 1);
    assert_eq!(siblings.len(), 2);
    assert!(diagnostics.is_empty());

    let ts_dir = temp_dir();
    std::fs::create_dir_all(&ts_dir).unwrap();
    write_island_page(&ts_dir);
    write_file(&ts_dir.join("counter.ts"), "export const x: number = 1;");
    let template = parse_template(&ts_dir.join("page.html"));
    let names = BTreeSet::from(["cart".to_string()]);
    let (_, siblings, diagnostics) = plan_island_assets(&template, &names);
    assert_eq!(siblings.len(), 1);
    assert!(diagnostics.is_empty());

    let bad_ts = temp_dir();
    std::fs::create_dir_all(&bad_ts).unwrap();
    write_island_page(&bad_ts);
    write_file(&bad_ts.join("counter.ts"), "const x: = ;");
    let template = parse_template(&bad_ts.join("page.html"));
    let (_, _, diagnostics) = plan_island_assets(&template, &names);
    assert!(diagnostics.iter().any(|d| d.contains("cannot compile")));

    let unreadable_ts = temp_dir();
    std::fs::create_dir_all(&unreadable_ts).unwrap();
    write_island_page(&unreadable_ts);
    write_file(&unreadable_ts.join("counter.ts"), "export const x = 1;");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = unreadable_ts.join("counter.ts");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let template = parse_template(&unreadable_ts.join("page.html"));
    let (_, _, diagnostics) = plan_island_assets(&template, &names);
    assert!(diagnostics.iter().any(|d| d.contains("cannot read")));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = unreadable_ts.join("counter.ts");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let bad_css = temp_dir();
    std::fs::create_dir_all(&bad_css).unwrap();
    write_island_page(&bad_css);
    write_file(&bad_css.join("counter.css"), "span {}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = bad_css.join("counter.css");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let template = parse_template(&bad_css.join("page.html"));
    let (_, _, diagnostics) = plan_island_assets(&template, &names);
    assert!(diagnostics.iter().any(|d| d.contains("cannot read")));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = bad_css.join("counter.css");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let bad_js = temp_dir();
    std::fs::create_dir_all(&bad_js).unwrap();
    write_island_page(&bad_js);
    write_file(&bad_js.join("counter.js"), "export const x = 1;");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = bad_js.join("counter.js");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let template = parse_template(&bad_js.join("page.html"));
    let (_, _, diagnostics) = plan_island_assets(&template, &names);
    assert!(diagnostics.iter().any(|d| d.contains("cannot read")));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = bad_js.join("counter.js");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let bad_template = temp_dir();
    std::fs::create_dir_all(&bad_template).unwrap();
    write_file(
        &bad_template.join("counter.html"),
        "<span></span><span></span>",
    );
    let source = "<link rel=\"insular-import\" href=\"./counter.html\"><div><counter :island=\"cart\"></counter></div>";
    let path = bad_template.join("page.html");
    write_file(&path, source);
    let template = parse_template(&path);
    let (_, _, diagnostics) = plan_island_assets(&template, &names);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.contains("cannot generate JS view"))
    );

    for dir in [
        dir,
        ts_dir,
        bad_ts,
        unreadable_ts,
        bad_css,
        bad_js,
        bad_template,
    ] {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn collect_self_island_assets_covers_success_and_failures() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let html = dir.join("button.html");
    write_file(&html, "<button></button>");
    write_file(&dir.join("button.css"), "button {}");
    write_file(&dir.join("button.js"), "export const x = 1;");
    let template = parse_template(&html);
    let (mut generated, mut siblings, mut diagnostics) = (Vec::new(), Vec::new(), Vec::new());
    collect_self_island_assets(
        &template,
        &html,
        "button",
        &mut generated,
        &mut siblings,
        &mut diagnostics,
    );
    assert_eq!(generated.len(), 1);
    assert_eq!(siblings.len(), 2);
    assert!(diagnostics.is_empty());

    let bad_dir = temp_dir();
    std::fs::create_dir_all(&bad_dir).unwrap();
    let bad_html = bad_dir.join("bad.html");
    write_file(&bad_html, "<span></span><span></span>");
    let template = parse_template(&bad_html);
    let (mut generated, mut siblings, mut diagnostics) = (Vec::new(), Vec::new(), Vec::new());
    collect_self_island_assets(
        &template,
        &bad_html,
        "bad",
        &mut generated,
        &mut siblings,
        &mut diagnostics,
    );
    assert!(diagnostics.iter().any(|d| d.contains("cannot generate")));

    let css_dir = temp_dir();
    std::fs::create_dir_all(&css_dir).unwrap();
    let css_html = css_dir.join("button.html");
    write_file(&css_html, "<button></button>");
    write_file(&css_dir.join("button.css"), "button {}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = css_dir.join("button.css");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let template = parse_template(&css_html);
    let (mut generated, mut siblings, mut diagnostics) = (Vec::new(), Vec::new(), Vec::new());
    collect_self_island_assets(
        &template,
        &css_html,
        "button",
        &mut generated,
        &mut siblings,
        &mut diagnostics,
    );
    assert!(diagnostics.iter().any(|d| d.contains("cannot read")));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = css_dir.join("button.css");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let js_dir = temp_dir();
    std::fs::create_dir_all(&js_dir).unwrap();
    let js_html = js_dir.join("button.html");
    write_file(&js_html, "<button></button>");
    write_file(&js_dir.join("button.js"), "export const x = 1;");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = js_dir.join("button.js");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let template = parse_template(&js_html);
    let (mut generated, mut siblings, mut diagnostics) = (Vec::new(), Vec::new(), Vec::new());
    collect_self_island_assets(
        &template,
        &js_html,
        "button",
        &mut generated,
        &mut siblings,
        &mut diagnostics,
    );
    assert!(diagnostics.iter().any(|d| d.contains("cannot read")));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = js_dir.join("button.js");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    for dir in [dir, bad_dir, css_dir, js_dir] {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn fail_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    Err(std::io::Error::other("boom"))
}

struct FailingWatchWatcher;

impl super::super::watch::PathWatcher for FailingWatchWatcher {
    fn watch(&mut self, _path: &Path, _mode: notify::RecursiveMode) -> notify::Result<()> {
        Err(notify::Error::generic("watch boom"))
    }
}

fn fail_watcher(
    _tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn super::super::watch::PathWatcher>> {
    Err(notify::Error::generic("boom"))
}

fn failing_watch_watcher(
    _tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn super::super::watch::PathWatcher>> {
    Ok(Box::new(FailingWatchWatcher))
}

struct AcceptingWatcher;

impl super::super::watch::PathWatcher for AcceptingWatcher {
    fn watch(&mut self, _path: &Path, _mode: notify::RecursiveMode) -> notify::Result<()> {
        Ok(())
    }
}

fn closed_channel_watcher(
    _tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn super::super::watch::PathWatcher>> {
    Ok(Box::new(AcceptingWatcher))
}

#[test]
fn run_with_runtime_reports_runtime_error() {
    assert_eq!(
        super::super::run_with_runtime(Path::new("."), 0, false, Output::Text, fail_runtime),
        ExitCode::FAILURE
    );
}

#[tokio::test]
async fn finish_server_reports_ok_and_error() {
    assert_eq!(
        super::super::finish_server(Box::pin(async { Ok(()) }), Output::Text).await,
        ExitCode::SUCCESS
    );
    assert_eq!(
        super::super::finish_server(
            Box::pin(async { Err(std::io::Error::other("boom")) }),
            Output::Text
        )
        .await,
        ExitCode::FAILURE
    );
}

#[test]
fn start_watcher_reports_create_and_register_errors() {
    let err = match super::super::watch::start_watcher(Path::new("."), fail_watcher) {
        Err(err) => err,
        Ok(_) => panic!("expected a watcher start error"),
    };
    assert_eq!(err.to_string(), "cannot start file watcher: boom");

    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let err = match super::super::watch::start_watcher(&dir, failing_watch_watcher) {
        Err(err) => err,
        Ok(_) => panic!("expected a watch registration error"),
    };
    assert_eq!(
        err.to_string(),
        format!("cannot watch {}: watch boom", dir.display())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn run_async_reports_watcher_registration_failure() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    assert_eq!(
        super::super::run_async_with(&dir, 0, false, Output::Text, failing_watch_watcher).await,
        ExitCode::FAILURE
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn watcher_run_finishes_when_channel_closes() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let watcher = super::super::watch::start_watcher(&dir, closed_channel_watcher).unwrap();
    let (tx, _rx) = tokio::sync::broadcast::channel(4);
    watcher.run(tx).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn process_watch_event_covers_branches() {
    use tokio::time::{Duration, Instant};

    let (tx, mut rx) = tokio::sync::broadcast::channel(4);
    let mut last_reload = Instant::now() - Duration::from_secs(1);

    super::super::watch::process_watch_event(
        Err(notify::Error::generic("bad")),
        &tx,
        &mut last_reload,
    );
    super::super::watch::process_watch_event(
        Ok(notify::Event::new(notify::EventKind::Any)),
        &tx,
        &mut last_reload,
    );
    let mut throttled = Instant::now();
    super::super::watch::process_watch_event(
        Ok(notify::Event::new(notify::EventKind::Modify(
            notify::event::ModifyKind::Any,
        ))),
        &tx,
        &mut throttled,
    );
    assert!(rx.try_recv().is_err());

    let mut fresh = Instant::now() - Duration::from_secs(1);
    super::super::watch::process_watch_event(
        Ok(notify::Event::new(notify::EventKind::Modify(
            notify::event::ModifyKind::Any,
        ))),
        &tx,
        &mut fresh,
    );
    assert!(matches!(rx.try_recv().unwrap(), GalleryEvent::Reload));
}

#[tokio::test]
async fn run_async_starts_server() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    let loop_dir = dir.clone();
    let handle =
        tokio::spawn(
            async move { super::super::run_async(&loop_dir, 0, false, Output::Text).await },
        );
    tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
    handle.abort();
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_reports_bind_error() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    assert_eq!(
        super::super::run(&dir, port, false, Output::Text),
        ExitCode::FAILURE
    );
    drop(listener);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn watch_loop_emits_reload_and_handles_missing_dir() {
    use tokio::time::{Duration, timeout};

    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    write_file(&dir.join("button.html"), "<button>Hi</button>");
    let (tx, mut rx) = tokio::sync::broadcast::channel(4);
    let loop_tx = tx.clone();
    let watcher =
        super::super::watch::start_watcher(&dir, super::super::watch::make_watcher).unwrap();
    let handle = tokio::spawn(async move {
        watcher.run(loop_tx).await;
    });
    tokio::time::sleep(Duration::from_millis(400)).await;
    write_file(&dir.join("button.html"), "<button>Changed</button>");
    let event = timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(event, GalleryEvent::Reload));
    handle.abort();

    let missing = temp_dir().join("missing-dir");
    let (tx, _rx) = tokio::sync::broadcast::channel(4);
    let watcher =
        super::super::watch::start_watcher(&missing, super::super::watch::make_watcher).unwrap();
    let handle = tokio::spawn(async move {
        watcher.run(tx).await;
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    handle.abort();
    let _ = std::fs::remove_dir_all(&dir);
}
