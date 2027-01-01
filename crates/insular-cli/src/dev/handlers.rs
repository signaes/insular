//! HTTP handlers, SSE events, and static file serving for the dev server.

use std::path::Path;
use std::sync::Arc;

use axum::{
    body::Body,
    extract::{Extension, Request, State},
    http::{HeaderValue, Response, StatusCode, header},
    response::sse::{Event, Sse},
};
use futures_util::stream::StreamExt as _;
use tokio::sync::{RwLock, broadcast};
use tokio::time::Duration;

use super::{DevEvent, DevState};

pub(super) async fn sse_handler(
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

pub(super) fn dev_event_to_sse(event: DevEvent) -> Event {
    match event {
        DevEvent::Reload => Event::default().event("reload").data(""),
        // `error` is reserved by EventSource for transport failures; a custom
        // build failure uses its own event name.
        DevEvent::Error(html) => Event::default().event("build-error").data(html),
        DevEvent::Clear => Event::default().event("clear").data(""),
    }
}

fn response_with_content_type(content_type: &'static str, body: Body) -> Response<Body> {
    let mut response = Response::new(body);
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}

fn not_found_response() -> Response<Body> {
    let mut response = Response::new(Body::from("Not found"));
    *response.status_mut() = StatusCode::NOT_FOUND;
    response
}

pub(super) async fn overlay_script_handler() -> Response<Body> {
    response_with_content_type("application/javascript", Body::from(OVERLAY_SCRIPT))
}

pub(super) const OVERLAY_SCRIPT: &str = r#"
(function () {
  function createErrorPanel(message) {
    const panel = document.createElement('div');
    panel.style.cssText = 'padding:1rem;white-space:pre-wrap;';
    const heading = document.createElement('h2');
    heading.style.cssText = 'margin:0 0 1rem;color:#c00;';
    heading.textContent = 'Build error';
    const body = document.createElement('pre');
    body.style.cssText = 'margin:0;font:inherit;white-space:pre-wrap;';
    body.textContent = message;
    panel.appendChild(heading);
    panel.appendChild(body);
    return panel;
  }

  function showError(message) {
    if (typeof message !== 'string' || message.length === 0) return;
    let overlay = document.getElementById('__insular_overlay__');
    if (!overlay) {
      overlay = document.createElement('div');
      overlay.id = '__insular_overlay__';
      overlay.style.cssText = 'position:fixed;top:0;left:0;right:0;bottom:0;background:#fff;color:#000;overflow:auto;z-index:99999;font:14px system-ui, sans-serif;';
      document.body.appendChild(overlay);
    }
    overlay.textContent = '';
    overlay.appendChild(createErrorPanel(message));
  }

  function hideError() {
    const overlay = document.getElementById('__insular_overlay__');
    if (overlay) overlay.remove();
  }

  const source = new EventSource('/__insular_events__');
  source.addEventListener('reload', () => location.reload());
  source.addEventListener('build-error', e => showError(e.data));
  source.addEventListener('error', () => {});
  source.addEventListener('clear', hideError);
})();
"#;

pub(super) async fn static_handler(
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

            response_with_content_type(content_type, body)
        }
        Err(_) => not_found_response(),
    }
}

pub(super) fn inject_overlay_script(html: &mut String) {
    let script = r#"<script src="/__insular_overlay__"></script>"#;

    if let Some(pos) = html.rfind("</body>") {
        html.insert_str(pos, script);
    } else {
        html.push_str(script);
    }
}

pub(super) fn guess_mime(path: &Path) -> &'static str {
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
