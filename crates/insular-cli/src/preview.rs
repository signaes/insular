//! The `insular preview` command.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use axum::{
    Extension, Router,
    body::Body,
    extract::{Path as AxumPath, State},
    http::{Response, StatusCode, header},
    response::sse::{Event, Sse},
    routing::get,
};
use futures_util::stream::StreamExt as _;
use insular_core::{Props, Slots, Template, TemplateError};
use notify::{EventKind, RecursiveMode, Watcher};
use tokio::sync::broadcast;
use tokio::time::{Duration, Instant};

/// Events broadcast to connected browsers.
#[derive(Clone)]
enum PreviewEvent {
    /// Instruct the browser to reload the page.
    Reload,
}

/// Run `insular preview` against a components directory.
pub fn run(dir: &Path, port: u16, open: bool) -> ExitCode {
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("error: cannot start async runtime: {err}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run_async(dir, port, open))
}

async fn run_async(dir: &Path, port: u16, open: bool) -> ExitCode {
    let (event_tx, _event_rx) = broadcast::channel::<PreviewEvent>(16);

    let watcher_dir = dir.to_path_buf();
    let watcher_tx = event_tx.clone();
    tokio::spawn(async move {
        watch_loop(&watcher_dir, watcher_tx).await;
    });

    let state = Arc::new(dir.to_path_buf());

    let app = Router::new()
        .route("/__preview_events__", get(sse_handler))
        .route("/__preview_overlay__", get(overlay_script_handler))
        .route("/", get(index_handler))
        .route("/raw/{*path}", get(raw_handler))
        .route("/{*path}", get(component_handler))
        .layer(Extension(event_tx.clone()))
        .with_state(state);

    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("error: cannot bind to port {port}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let url = format!("http://127.0.0.1:{port}/");
    println!("Preview gallery on {url}");

    if open {
        let _ = crate::dev::open_browser(&url);
    }

    let server = axum::serve(listener, app);
    if let Err(err) = server.await {
        eprintln!("error: server failed: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

/// Watch the components directory and broadcast reload events.
async fn watch_loop(dir: &Path, event_tx: broadcast::Sender<PreviewEvent>) {
    let (notify_tx, mut notify_rx) =
        tokio::sync::mpsc::channel::<notify::Result<notify::Event>>(32);

    let mut watcher = match notify::recommended_watcher(move |res| {
        let _ = notify_tx.blocking_send(res);
    }) {
        Ok(w) => w,
        Err(err) => {
            eprintln!("error: cannot start file watcher: {err}");
            return;
        }
    };

    if dir.exists() {
        let _ = watcher.watch(dir, RecursiveMode::Recursive);
    }

    let mut last_reload = Instant::now() - Duration::from_secs(1);

    while let Some(res) = notify_rx.recv().await {
        let Ok(event) = res else { continue };

        match event.kind {
            EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_) => {}
            _ => continue,
        }

        if last_reload.elapsed() < Duration::from_millis(200) {
            continue;
        }
        last_reload = Instant::now();

        let _ = event_tx.send(PreviewEvent::Reload);
    }
}

/// SSE endpoint that streams reload events to the browser overlay.
async fn sse_handler(
    Extension(event_tx): Extension<broadcast::Sender<PreviewEvent>>,
) -> impl axum::response::IntoResponse {
    let rx = event_tx.subscribe();
    let stream = tokio_stream::wrappers::BroadcastStream::new(rx);

    Sse::new(stream.filter_map(|event| async move {
        event
            .ok()
            .map(|_| Ok::<_, std::convert::Infallible>(Event::default().data("reload")))
    }))
    .keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text(""),
    )
}

/// Render the gallery index page listing all components.
async fn index_handler(State(dir): State<Arc<PathBuf>>) -> Response<Body> {
    let files = collect_html_files(&dir);

    let mut html = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Preview</title></head><body><h1>Component gallery</h1>\n",
    );

    if files.is_empty() {
        html.push_str("<p>No components found.</p>");
    } else {
        html.push_str("<ul>\n");
        for (relative, _) in files {
            let url = format!("/{}", relative.replace('\\', "/"));
            html.push_str(&format!(
                "<li><a href=\"{url}\">{relative}</a> (<a href=\"/raw/{relative}\">raw</a>)</li>\n"
            ));
        }
        html.push_str("</ul>\n");
    }

    html.push_str("<script src=\"/__preview_overlay__\"></script></body></html>");

    Response::builder()
        .header(header::CONTENT_TYPE, "text/html")
        .body(Body::from(html))
        .unwrap()
}

/// Serve the raw source of a component.
async fn raw_handler(
    State(dir): State<Arc<PathBuf>>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = dir.join(&path);
    if !file_path.starts_with(dir.as_path()) {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body(Body::from("Forbidden"))
            .unwrap();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => Response::builder()
            .header(header::CONTENT_TYPE, "text/plain")
            .body(Body::from(source))
            .unwrap(),
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("Not found"))
            .unwrap(),
    }
}

/// Render a single component with optional `.preview.json` props.
async fn component_handler(
    State(dir): State<Arc<PathBuf>>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = dir.join(&path);
    if !file_path.starts_with(dir.as_path()) {
        return Response::builder()
            .status(StatusCode::FORBIDDEN)
            .body(Body::from("Forbidden"))
            .unwrap();
    }

    if !file_path.exists() || file_path.extension().and_then(|s| s.to_str()) != Some("html") {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("Not found"))
            .unwrap();
    }

    let props = load_preview_props(&file_path).await;

    let mut html = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Preview</title></head><body>\n",
    );

    match Template::parse_file(&file_path) {
        Ok(template) => {
            let rendered = template.render(&props, &Slots::default());
            html.push_str(&format!("<h1>{path}</h1><p><a href=\"/\">index</a> · <a href=\"/raw/{path}\">raw source</a></p>\n"));
            html.push_str("<hr>\n");
            html.push_str(&rendered);
        }
        Err(TemplateError { diagnostics }) => {
            html.push_str("<h1 style=\"color:#c00;\">Diagnostic</h1><pre>");
            for diagnostic in diagnostics {
                html.push_str(&format!(
                    "{}:{}:{}: {}\n",
                    diagnostic.path.display(),
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message
                ));
            }
            html.push_str("</pre>");
        }
    }

    html.push_str("<script src=\"/__preview_overlay__\"></script></body></html>");

    Response::builder()
        .header(header::CONTENT_TYPE, "text/html")
        .body(Body::from(html))
        .unwrap()
}

/// Load props from a sibling `.preview.json` file, if present.
async fn load_preview_props(file_path: &Path) -> Props {
    let preview_path = file_path.with_extension("preview.json");
    if !preview_path.exists() {
        return BTreeMap::new();
    }

    match tokio::fs::read_to_string(&preview_path).await {
        Ok(source) => match insular_core::json::decode(&source) {
            Ok(insular_core::Value::Map(map)) => map,
            _ => BTreeMap::new(),
        },
        Err(_) => BTreeMap::new(),
    }
}

/// Serve the live-reload overlay script used by the preview gallery.
async fn overlay_script_handler() -> Response<Body> {
    Response::builder()
        .header(header::CONTENT_TYPE, "application/javascript")
        .body(Body::from(OVERLAY_SCRIPT))
        .unwrap()
}

/// Live-reload overlay script for `insular preview`.
const OVERLAY_SCRIPT: &str = r#"
(function () {
  const source = new EventSource('/__preview_events__');
  source.addEventListener('reload', () => location.reload());
})();
"#;

/// Collect all `.html` files under `dir`, returning their relative path and full path.
fn collect_html_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    collect_html_files_recursive(dir, dir, &mut files);
    files
}

/// Recursively collect `.html` files.
fn collect_html_files_recursive(root: &Path, current: &Path, files: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_html_files_recursive(root, &path, files);
        } else if path.extension().and_then(|s| s.to_str()) == Some("html") {
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let relative_str = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            files.push((relative_str, path));
        }
    }
}
