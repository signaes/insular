//! The `insular gallery` command.
//!
//! Serves a storybook-like browser UI for a directory of components. Components
//! may be flat `.html` files or directories (`<name>/<name>.html`). Each
//! component is rendered with props from sibling `.preview.json` files, and
//! the browser reloads automatically when any file changes.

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
use insular_core::{Props, Slots, Template, TemplateError, Value};
use notify::{EventKind, RecursiveMode, Watcher};
use tokio::sync::broadcast;
use tokio::time::{Duration, Instant};

/// Events broadcast to connected browsers.
#[derive(Clone)]
enum GalleryEvent {
    /// Instruct the browser to reload the page.
    Reload,
}

use insular::site::components::ComponentEntry;

/// Run `insular gallery` against a components directory.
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
    let (event_tx, _event_rx) = broadcast::channel::<GalleryEvent>(16);

    let watcher_dir = dir.to_path_buf();
    let watcher_tx = event_tx.clone();
    tokio::spawn(async move {
        watch_loop(&watcher_dir, watcher_tx).await;
    });

    let state = Arc::new(dir.to_path_buf());

    let app = Router::new()
        .route("/__gallery_events__", get(sse_handler))
        .route("/__gallery_overlay__", get(overlay_script_handler))
        .route("/", get(index_handler))
        .route("/css/{*path}", get(css_handler))
        .route("/raw/{*path}", get(raw_handler))
        .route("/component/{*path}", get(component_handler))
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
    println!("Gallery on {url}");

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
async fn watch_loop(dir: &Path, event_tx: broadcast::Sender<GalleryEvent>) {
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

        let _ = event_tx.send(GalleryEvent::Reload);
    }
}

/// SSE endpoint that streams reload events to the browser overlay.
async fn sse_handler(
    Extension(event_tx): Extension<broadcast::Sender<GalleryEvent>>,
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

/// Render the gallery index page listing all components grouped by directory.
async fn index_handler(State(dir): State<Arc<PathBuf>>) -> Response<Body> {
    let components = insular::site::components::discover(&dir);
    let grouped = group_components(&dir, &components);

    let mut html = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Component Gallery</title><style>",
    );
    html.push_str(GALLERY_CSS);
    html.push_str("</style></head><body><header><h1>Component Gallery</h1></header><main>\n");

    if grouped.is_empty() {
        html.push_str("<p class=\"empty\">No components found.</p>");
    } else {
        for (group, items) in grouped {
            html.push_str(&format!(
                "<section class=\"group\"><h2>{}</h2><ul>\n",
                html_escape(&group)
            ));
            for component in items {
                let relative = insular::site::components::relative_path(&dir, &component.html_path)
                    .unwrap_or_default();
                let url = format!("/component/{relative}");
                let raw_url = format!("/raw/{relative}");
                html.push_str(&format!(
                    "<li><a class=\"component-link\" href=\"{url}\">{}</a> \
                     <a class=\"raw-link\" href=\"{raw_url}\">raw</a></li>\n",
                    html_escape(&relative)
                ));
            }
        }
        html.push_str("</ul></section>\n");
    }

    html.push_str("</main><script src=\"/__gallery_overlay__\"></script></body></html>");

    Response::builder()
        .header(header::CONTENT_TYPE, "text/html")
        .body(Body::from(html))
        .unwrap()
}

/// Render a single component with all of its preview variants.
async fn component_handler(
    State(dir): State<Arc<PathBuf>>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = dir.join(&path);
    if !file_path.starts_with(dir.as_path()) {
        return forbidden_response();
    }

    if !file_path.exists() || file_path.extension().and_then(|s| s.to_str()) != Some("html") {
        return not_found_response();
    }

    let variants = insular::site::components::list_preview_variants(&file_path);
    let relative = path.replace('\\', "/");
    let group = insular::site::components::component_group(&relative);

    let css_path = file_path.with_extension("css");
    let css_link = if css_path.is_file() {
        format!(
            "<link rel=\"stylesheet\" href=\"/css/{relative}\">\n",
            relative =
                insular::site::components::relative_path(&dir, &css_path).unwrap_or_default()
        )
    } else {
        String::new()
    };

    let mut html = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Component Gallery</title><style>",
    );
    html.push_str(GALLERY_CSS);
    html.push_str("</style>");
    html.push_str(&css_link);
    html.push_str("</head><body><header>");
    html.push_str(&format!(
        "<nav><a href=\"/\">Gallery</a> / <span>{}</span></nav>\n",
        html_escape(&relative)
    ));
    html.push_str(&format!("<h1>{}</h1>", html_escape(&relative)));
    html.push_str(&format!(
        "<p class=\"meta\">group: {} · <a href=\"/raw/{relative}\">raw source</a></p>\n",
        html_escape(&group)
    ));
    html.push_str("</header><main>\n");

    match Template::parse_file(&file_path) {
        Ok(template) => {
            if variants.is_empty() {
                html.push_str(render_variant_section(&template, None, &BTreeMap::new()).as_str());
            } else {
                for variant in variants {
                    html.push_str(&render_variant_section(
                        &template,
                        variant.name,
                        &variant.props,
                    ));
                }
            }
        }
        Err(TemplateError { diagnostics }) => {
            html.push_str(
                "<section class=\"variant\"><h2>Diagnostics</h2><pre class=\"diagnostic\">",
            );
            for diagnostic in diagnostics {
                html.push_str(&html_escape(&format!(
                    "{}:{}:{}: {}\n",
                    diagnostic.path.display(),
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message
                )));
            }
            html.push_str("</pre></section>");
        }
    }

    html.push_str("</main><script src=\"/__gallery_overlay__\"></script></body></html>");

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
        return forbidden_response();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => Response::builder()
            .header(header::CONTENT_TYPE, "text/plain")
            .body(Body::from(source))
            .unwrap(),
        Err(_) => not_found_response(),
    }
}

/// Serve a component's optional CSS file.
async fn css_handler(
    State(dir): State<Arc<PathBuf>>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = dir.join(&path);
    if !file_path.starts_with(dir.as_path()) {
        return forbidden_response();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => Response::builder()
            .header(header::CONTENT_TYPE, "text/css")
            .body(Body::from(source))
            .unwrap(),
        Err(_) => not_found_response(),
    }
}

/// Serve the live-reload overlay script used by the gallery.
async fn overlay_script_handler() -> Response<Body> {
    Response::builder()
        .header(header::CONTENT_TYPE, "application/javascript")
        .body(Body::from(OVERLAY_SCRIPT))
        .unwrap()
}

/// Render one variant section, including its name, props summary, and output.
fn render_variant_section(template: &Template, name: Option<String>, props: &Props) -> String {
    let title = match &name {
        Some(n) => format!("Variant: {n}"),
        None => "Default variant".to_string(),
    };

    let mut section = String::from("<section class=\"variant\">");
    section.push_str(&format!("<h2>{}</h2>\n", html_escape(&title)));

    let rendered = template.render(props, &Slots::default());
    section.push_str("<div class=\"preview\">");
    section.push_str(&rendered);
    section.push_str("</div>\n");

    section.push_str("<details><summary>Props</summary><pre class=\"props\">");
    section.push_str(&html_escape(&insular_core::json::encode(&Value::Map(
        props.clone(),
    ))));
    section.push_str("</pre></details>\n");

    section.push_str("</section>\n");
    section
}

/// Group components by their directory path for the index page.
pub(crate) fn group_components(
    root: &Path,
    components: &[ComponentEntry],
) -> BTreeMap<String, Vec<ComponentEntry>> {
    let mut grouped: BTreeMap<String, Vec<ComponentEntry>> = BTreeMap::new();
    for component in components {
        let relative = insular::site::components::relative_path(root, &component.html_path)
            .unwrap_or_default();
        let group = insular::site::components::component_group(&relative);
        grouped.entry(group).or_default().push(component.clone());
    }
    grouped
}

fn forbidden_response() -> Response<Body> {
    Response::builder()
        .status(StatusCode::FORBIDDEN)
        .body(Body::from("Forbidden"))
        .unwrap()
}

fn not_found_response() -> Response<Body> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Body::from("Not found"))
        .unwrap()
}

/// Escape a small set of HTML characters for insertion into the gallery UI.
pub(crate) fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\"', "&quot;")
}

/// Live-reload overlay script for `insular gallery`.
const OVERLAY_SCRIPT: &str = r#"
(function () {
  const source = new EventSource('/__gallery_events__');
  source.addEventListener('reload', () => location.reload());
})();
"#;

/// Minimal stylesheet for the gallery pages.
const GALLERY_CSS: &str = r#"
:root {
  color-scheme: light dark;
  --bg: #f8f9fa;
  --fg: #212529;
  --muted: #6c757d;
  --border: #dee2e6;
  --accent: #0d6efd;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #121212;
    --fg: #e9ecef;
    --muted: #adb5bd;
    --border: #343a40;
    --accent: #4dabf7;
  }
}
* { box-sizing: border-box; }
body {
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  margin: 0;
  padding: 0;
  background: var(--bg);
  color: var(--fg);
  line-height: 1.5;
}
header, main { padding: 1.5rem; max-width: 960px; margin: 0 auto; }
header { border-bottom: 1px solid var(--border); }
h1 { margin: 0 0 0.5rem; }
h2 { margin: 1.5rem 0 0.75rem; font-size: 1.25rem; }
nav a { color: var(--accent); text-decoration: none; }
.meta { color: var(--muted); margin: 0; }
.group { margin-bottom: 1.5rem; }
.group h2 { margin: 0 0 0.5rem; font-size: 1rem; text-transform: uppercase; color: var(--muted); }
.group ul { list-style: none; margin: 0; padding: 0; }
.group li { padding: 0.35rem 0; }
.component-link { color: var(--accent); text-decoration: none; font-weight: 500; }
.raw-link { color: var(--muted); font-size: 0.875rem; margin-left: 0.5rem; }
.empty { color: var(--muted); }
.variant {
  border: 1px solid var(--border);
  border-radius: 0.5rem;
  padding: 1rem;
  margin-bottom: 1.5rem;
}
.variant h2 { margin-top: 0; }
.preview {
  border: 2px dashed var(--border);
  border-radius: 0.25rem;
  padding: 1rem;
  margin: 0.5rem 0 1rem;
  background: rgba(127,127,127,0.05);
}
.props, .diagnostic {
  background: rgba(127,127,127,0.1);
  padding: 0.75rem;
  border-radius: 0.25rem;
  overflow-x: auto;
  font-size: 0.875rem;
}
.diagnostic { color: #dc3545; }
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    fn temp_dir() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-gallery-tests-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn collect_components_groups_by_directory() {
        let dir = temp_dir();
        write_file(&dir.join("a.html"), "<p>a</p>");
        write_file(&dir.join("b.html"), "<p>b</p>");
        write_file(&dir.join("feedback/alert.html"), "<p>alert</p>");

        let components = insular::site::components::discover(&dir);
        assert_eq!(components.len(), 3);

        let grouped = group_components(&dir, &components);
        assert_eq!(grouped.get("").unwrap().len(), 2);
        assert_eq!(grouped.get("feedback").unwrap().len(), 1);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn component_group_extracts_directory() {
        assert_eq!(insular::site::components::component_group("card.html"), "");
        assert_eq!(
            insular::site::components::component_group("feedback/alert.html"),
            "feedback"
        );
        assert_eq!(
            insular::site::components::component_group("a/b/c.html"),
            "a/b"
        );
    }

    #[test]
    fn list_variants_finds_default_and_named() {
        let dir = temp_dir();
        let component = dir.join("button.html");
        write_file(&component, "<button>{{ label }}</button>");
        write_file(&dir.join("button.preview.json"), r#"{"label":"default"}"#);
        write_file(
            &dir.join("button.preview.primary.json"),
            r#"{"label":"primary"}"#,
        );
        write_file(
            &dir.join("button.preview.disabled.json"),
            r#"{"label":"disabled"}"#,
        );

        let variants = insular::site::components::list_preview_variants(&component);
        assert_eq!(variants.len(), 3);
        assert!(variants[0].name.is_none());
        assert_eq!(variants[1].name.as_deref(), Some("disabled"));
        assert_eq!(variants[2].name.as_deref(), Some("primary"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn index_handler_lists_components() {
        let dir = temp_dir();
        write_file(&dir.join("card.html"), "<p>card</p>");
        write_file(&dir.join("feedback/alert.html"), "<p>alert</p>");

        let response = index_handler(State(Arc::new(dir.clone()))).await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("card.html"));
        assert!(text.contains("feedback"));
        assert!(text.contains("alert.html"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_renders_variants() {
        let dir = temp_dir();
        let component = dir.join("button.html");
        write_file(&component, "<button>{{ label }}</button>");
        write_file(&dir.join("button.preview.json"), r#"{"label":"hello"}"#);

        let response = component_handler(
            State(Arc::new(dir.clone())),
            AxumPath("button.html".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("Default variant"));
        assert!(text.contains("<button>hello</button>"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_returns_404_for_missing_file() {
        let dir = temp_dir();

        let response = component_handler(
            State(Arc::new(dir.clone())),
            AxumPath("missing.html".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn raw_handler_serves_source() {
        let dir = temp_dir();
        write_file(&dir.join("source.html"), "<p>source</p>");

        let response = raw_handler(
            State(Arc::new(dir.clone())),
            AxumPath("source.html".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert_eq!(text, "<p>source</p>");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn css_handler_serves_component_styles() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Hi</button>");
        write_file(&dir.join("button.css"), "button { color: red; }");

        let response = css_handler(
            State(Arc::new(dir.clone())),
            AxumPath("button.css".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert_eq!(text, "button { color: red; }");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_links_css() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Hi</button>");
        write_file(&dir.join("button.css"), "button { color: red; }");

        let response = component_handler(
            State(Arc::new(dir.clone())),
            AxumPath("button.html".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/button.css\">"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_renders_directory_component_variants() {
        let dir = temp_dir();
        write_file(
            &dir.join("button/button.html"),
            "<button>{{ label }}</button>",
        );
        write_file(
            &dir.join("button/button.preview.json"),
            r#"{"label":"hello"}"#,
        );
        write_file(
            &dir.join("button/button.preview.primary.json"),
            r#"{"label":"primary"}"#,
        );

        let response = component_handler(
            State(Arc::new(dir.clone())),
            AxumPath("button/button.html".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("Default variant"));
        assert!(text.contains("Variant: primary"));
        assert!(text.contains("<button>hello</button>"));
        assert!(text.contains("<button>primary</button>"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_links_directory_component_css() {
        let dir = temp_dir();
        write_file(&dir.join("button/button.html"), "<button>Hi</button>");
        write_file(&dir.join("button/button.css"), "button { color: red; }");

        let response = component_handler(
            State(Arc::new(dir.clone())),
            AxumPath("button/button.html".to_string()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/button/button.css\">"));

        std::fs::remove_dir_all(&dir).ok();
    }
}
