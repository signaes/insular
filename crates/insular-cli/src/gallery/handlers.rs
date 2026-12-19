//! HTTP handlers for the gallery routes (except component previews).

use axum::{
    Extension,
    body::Body,
    extract::{Path as AxumPath, State},
    http::{Response, StatusCode},
    response::sse::{Event, Sse},
};
use futures_util::stream::StreamExt as _;
use tokio::sync::broadcast;
use tokio::time::Duration;

use super::pages::group_components;
use super::styles::{GALLERY_CSS, OVERLAY_SCRIPT};
use super::util::{
    escape_href_path, forbidden_response, html_escape, not_found_response, response,
};
use super::{GalleryEvent, GalleryState};

/// SSE endpoint that streams reload events to the browser overlay.
pub(super) async fn sse_handler(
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
pub(super) async fn index_handler(State(state): State<GalleryState>) -> Response<Body> {
    let components = insular::site::components::discover(&state.dir);
    let grouped = group_components(&state.dir, &components);

    let mut html = String::from(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\
         <title>Component Gallery</title><style>",
    );
    html.push_str(GALLERY_CSS);
    html.push_str("</style></head><body class=\"gallery\"><header><h1>Component Gallery</h1></header><main>\n");

    if grouped.is_empty() {
        html.push_str("<p class=\"empty\">No components found.</p>");
    } else {
        for (group, items) in grouped {
            html.push_str(&format!(
                "<section class=\"group\"><h2>{}</h2><ul>\n",
                html_escape(&group)
            ));

            for component in items {
                let relative =
                    insular::site::components::relative_path(&state.dir, &component.html_path)
                        .unwrap_or_default();
                let encoded = escape_href_path(&relative);
                let url = format!("/component/{encoded}");
                let raw_url = format!("/raw/{encoded}");
                html.push_str(&format!(
                    "<li><a class=\"component-link\" href=\"{url}\">{}</a> \
                     <a class=\"raw-link\" href=\"{raw_url}\">raw</a></li>\n",
                    html_escape(&relative)
                ));
            }
            html.push_str("</ul></section>\n");
        }
    }

    html.push_str("</main><script src=\"/__gallery_overlay__\"></script></body></html>");

    response(StatusCode::OK, Some("text/html"), Body::from(html))
}

/// Serve the raw source of a component.
pub(super) async fn raw_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = state.dir.join(&path);

    if !file_path.starts_with(state.dir.as_path()) {
        return forbidden_response();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => response(StatusCode::OK, Some("text/plain"), Body::from(source)),
        Err(_) => not_found_response(),
    }
}

/// Serve a component's optional CSS file.
pub(super) async fn css_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = state.dir.join(&path);

    if !file_path.starts_with(state.dir.as_path()) {
        return forbidden_response();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => response(StatusCode::OK, Some("text/css"), Body::from(source)),
        Err(_) => not_found_response(),
    }
}

/// Serve a bridge test partial from the `bridge/` directory.
pub(super) async fn bridge_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let bridge_dir = state.dir.join("bridge");
    let file_path = bridge_dir.join(&path);

    if !file_path.starts_with(bridge_dir.as_path()) {
        return forbidden_response();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => response(StatusCode::OK, Some("text/html"), Body::from(source)),
        Err(_) => not_found_response(),
    }
}

/// Serve the live-reload overlay script used by the gallery.
pub(super) async fn overlay_script_handler() -> Response<Body> {
    response(
        StatusCode::OK,
        Some("application/javascript"),
        Body::from(OVERLAY_SCRIPT),
    )
}

/// Serve a generated island asset from the in-memory cache.
pub(super) async fn island_asset_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let assets = state.assets.read().await;

    let Some(asset) = assets.get(&path) else {
        return not_found_response();
    };

    response(
        StatusCode::OK,
        Some(asset.content_type),
        Body::from(asset.content.clone()),
    )
}
