//! The `insular dev` command.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use crate::output::Output;

use axum::{
    Extension, Router,
    body::Body,
    extract::{Request, State},
    http::{Response, StatusCode, header},
    response::sse::{Event, Sse},
    routing::get,
};
use futures_util::stream::StreamExt as _;
use insular::{BuildOptions, Site};
use notify::{EventKind, RecursiveMode, Watcher};
use tokio::sync::{RwLock, broadcast};
use tokio::time::{Duration, Instant};

/// Shared dev server state.
struct DevState {
    dir: PathBuf,
    out: PathBuf,
    last_error: Option<String>,
}

/// Events broadcast to connected browsers.
#[derive(Clone)]
enum DevEvent {
    Reload,
    Error(String),
    Clear,
}

/// Run `insular dev`.
pub fn run(dir: &Path, port: u16, open: bool, output: Output) -> ExitCode {
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(err) => {
            output.error(&format!("cannot start async runtime: {err}"));
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run_async(dir, port, open, output))
}

async fn run_async(dir: &Path, port: u16, open: bool, output: Output) -> ExitCode {
    let out = dir.join("dist");
    let state = Arc::new(RwLock::new(DevState {
        dir: dir.to_path_buf(),
        out: out.clone(),
        last_error: None,
    }));

    let (event_tx, _event_rx) = broadcast::channel::<DevEvent>(16);

    if let Err(err) = initial_build(&state, output).await {
        output.error(&err);
        return ExitCode::FAILURE;
    }

    let watcher_state = state.clone();
    let watcher_tx = event_tx.clone();
    tokio::spawn(async move {
        watch_loop(&watcher_state, watcher_tx).await;
    });

    let app = Router::new()
        .route("/__insular_events__", get(sse_handler))
        .route("/__insular_overlay__", get(overlay_script_handler))
        .fallback(static_handler)
        .layer(Extension(event_tx.clone()))
        .with_state(state.clone());

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("error: cannot bind to port {port}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let url = format!("http://127.0.0.1:{port}/");
    output.print_text(&format!("Serving on {url}"));

    if open {
        let _ = open_browser(&url);
    }

    let server = axum::serve(listener, app);
    if let Err(err) = server.await {
        output.error(&format!("server failed: {err}"));
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

async fn initial_build(state: &Arc<RwLock<DevState>>, output: Output) -> Result<(), String> {
    let (dir, out) = {
        let s = state.read().await;
        (s.dir.clone(), s.out.clone())
    };

    match build(&dir, &out).await {
        Ok(report) => {
            output.print_text(&format!(
                "Built {} page(s), {} asset(s), {} island(s) → {}",
                report.pages,
                report.assets,
                report.islands,
                report.out.display()
            ));
            Ok(())
        }
        Err(err) => {
            let mut s = state.write().await;
            s.last_error = Some(err.clone());
            Err(err)
        }
    }
}

async fn build(dir: &Path, out: &Path) -> Result<insular::BuildReport, String> {
    let site = Site::load(dir).map_err(|err| format!("{err}"))?;
    let options = BuildOptions {
        out: Some(out.strip_prefix(dir).unwrap_or(out).to_path_buf()),
        clean: true,
        dry_run: false,
    };

    site.build(&options).map_err(|err| match err {
        insular::SiteError::Diagnostics(diagnostics) => diagnostics
            .iter()
            .map(|d| {
                format!(
                    "{}:{}:{}: {}",
                    d.path.display(),
                    d.line,
                    d.column,
                    d.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        err => format!("{err}"),
    })
}

async fn watch_loop(state: &Arc<RwLock<DevState>>, event_tx: broadcast::Sender<DevEvent>) {
    let (notify_tx, mut notify_rx) =
        tokio::sync::mpsc::channel::<notify::Result<notify::Event>>(32);

    let dir = state.read().await.dir.clone();
    let mut watcher = match notify::recommended_watcher(move |res| {
        let _ = notify_tx.blocking_send(res);
    }) {
        Ok(w) => w,
        Err(err) => {
            eprintln!("error: cannot start file watcher: {err}");
            return;
        }
    };

    let paths = [
        "pages",
        "layouts",
        "content",
        "data",
        "components",
        "static",
        "insular.json",
    ];

    for name in paths {
        let path = dir.join(name);
        if path.exists() {
            let mode = if path.is_dir() {
                RecursiveMode::Recursive
            } else {
                RecursiveMode::NonRecursive
            };
            let _ = watcher.watch(&path, mode);
        }
    }

    let mut last_build = Instant::now() - Duration::from_secs(1);

    while let Some(res) = notify_rx.recv().await {
        let Ok(event) = res else { continue };

        match event.kind {
            EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_) => {}
            _ => continue,
        }

        if last_build.elapsed() < Duration::from_millis(200) {
            continue;
        }
        last_build = Instant::now();

        let (dir, out) = {
            let s = state.read().await;
            (s.dir.clone(), s.out.clone())
        };

        match build(&dir, &out).await {
            Ok(report) => {
                println!(
                    "Rebuilt {} page(s), {} asset(s)",
                    report.pages, report.assets
                );
                {
                    let mut s = state.write().await;
                    s.last_error = None;
                }
                let _ = event_tx.send(DevEvent::Clear);
                let _ = event_tx.send(DevEvent::Reload);
            }
            Err(err) => {
                eprintln!("Build error:\n{err}");
                {
                    let mut s = state.write().await;
                    s.last_error = Some(err.clone());
                }
                let _ = event_tx.send(DevEvent::Error(err));
            }
        }
    }
}

async fn sse_handler(
    Extension(event_tx): Extension<broadcast::Sender<DevEvent>>,
) -> impl axum::response::IntoResponse {
    let rx = event_tx.subscribe();
    let stream = tokio_stream::wrappers::BroadcastStream::new(rx);

    Sse::new(stream.filter_map(|event| async move {
        let event = event.ok()?;
        Some(Ok::<_, std::convert::Infallible>(dev_event_to_sse(event)))
    }))
    .keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text(""),
    )
}

fn dev_event_to_sse(event: DevEvent) -> Event {
    match event {
        DevEvent::Reload => Event::default().event("reload").data(""),
        DevEvent::Error(html) => Event::default().event("error").data(html),
        DevEvent::Clear => Event::default().event("clear").data(""),
    }
}

async fn overlay_script_handler() -> Response<Body> {
    Response::builder()
        .header(header::CONTENT_TYPE, "application/javascript")
        .body(Body::from(OVERLAY_SCRIPT))
        .unwrap()
}

const OVERLAY_SCRIPT: &str = r#"
(function () {
  function showError(html) {
    let overlay = document.getElementById('__insular_overlay__');
    if (!overlay) {
      overlay = document.createElement('div');
      overlay.id = '__insular_overlay__';
      overlay.style.cssText = 'position:fixed;top:0;left:0;right:0;bottom:0;background:#fff;color:#000;overflow:auto;z-index:99999;font:14px system-ui, sans-serif;';
      document.body.appendChild(overlay);
    }
    overlay.innerHTML = '<div style="padding:1rem;white-space:pre-wrap;"><h2 style="margin:0 0 1rem;color:#c00;">Build error</h2>' + html + '</div>';
  }

  function hideError() {
    const overlay = document.getElementById('__insular_overlay__');
    if (overlay) overlay.remove();
  }

  const source = new EventSource('/__insular_events__');
  source.addEventListener('reload', () => location.reload());
  source.addEventListener('error', e => showError(e.data));
  source.addEventListener('clear', hideError);
})();
"#;

async fn static_handler(
    State(state): State<Arc<RwLock<DevState>>>,
    request: Request<Body>,
) -> Response<Body> {
    let out = state.read().await.out.clone();
    let path = request.uri().path();
    let mut file_path = out.join(path.trim_start_matches('/'));

    if file_path.is_dir() {
        file_path.push("index.html");
    }

    match tokio::fs::read(&file_path).await {
        Ok(bytes) => {
            let content_type = guess_mime(&file_path);
            let body = if content_type == "text/html" {
                let mut html = String::from_utf8_lossy(&bytes).into_owned();
                inject_overlay_script(&mut html);
                Body::from(html)
            } else {
                Body::from(bytes)
            };

            Response::builder()
                .header(header::CONTENT_TYPE, content_type)
                .body(body)
                .unwrap()
        }
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("Not found"))
            .unwrap(),
    }
}

fn inject_overlay_script(html: &mut String) {
    let script = r#"<script src="/__insular_overlay__"></script>"#;
    if let Some(pos) = html.rfind("</body>") {
        html.insert_str(pos, script);
    } else {
        html.push_str(script);
    }
}

fn guess_mime(path: &Path) -> &'static str {
    match path.extension().and_then(|s| s.to_str()) {
        Some("html") | Some("htm") => "text/html",
        Some("css") => "text/css",
        Some("js") => "application/javascript",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Open `url` in the default browser.
pub(crate) fn open_browser(url: &str) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(url).spawn()?;
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(url).spawn()?;
    #[cfg(target_os = "windows")]
    std::process::Command::new("cmd")
        .args(["/C", "start", url])
        .spawn()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let text =
            serialize_event(dev_event_to_sse(DevEvent::Error("bad build".to_string()))).await;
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
}
