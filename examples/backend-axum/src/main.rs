//! Example Axum server that renders insular pages and components at request
//! time through `insular::ViewEngine`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    Router,
    extract::{Path, State},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use insular::{Value, ViewEngine};

#[derive(Clone)]
struct AppState {
    engine: Arc<ViewEngine>,
    root: PathBuf,
}

fn props(value: &str) -> BTreeMap<String, Value> {
    serde_json::from_str::<BTreeMap<String, serde_json::Value>>(value)
        .expect("valid JSON object")
        .into_iter()
        .map(|(k, v)| (k, json_to_value(v)))
        .collect()
}

fn json_to_value(value: serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::from(i)
            } else {
                Value::from(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => Value::from(s),
        serde_json::Value::Array(a) => Value::List(a.into_iter().map(json_to_value).collect()),
        serde_json::Value::Object(o) => {
            Value::Map(o.into_iter().map(|(k, v)| (k, json_to_value(v))).collect())
        }
    }
}

fn asset_url(root: &std::path::Path, path: &std::path::Path) -> String {
    format!(
        "/{}",
        path.strip_prefix(root)
            .unwrap_or(path)
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/")
    )
}

fn link_component_assets(state: &AppState, tag: &str) -> String {
    let mut out = String::new();
    if let Ok(assets) = state.engine.component_assets(tag) {
        if let Some(tag) = assets.link_tag(|p| asset_url(&state.root, p)) {
            out.push_str(&tag);
        }
    }
    out
}

async fn index(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let html = state
        .engine
        .render_page("index", &props(r#"{"title":"Home"}"#), None)
        .map_err(AppError)?;
    Ok(Html(html))
}

async fn about(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let html = state
        .engine
        .render_page(
            "about",
            &props(r#"{"title":"About","description":"This page is rendered by ViewEngine."}"#),
            None,
        )
        .map_err(AppError)?;
    Ok(Html(html))
}

async fn card(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let fragment = state
        .engine
        .render(
            "card",
            &props(
                r#"{"title":"Hello","body":"This component was rendered by a backend endpoint."}"#,
            ),
        )
        .map_err(AppError)?;

    let links = link_component_assets(&state, "card");

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>Card · Insular Backend</title>
    <link rel="stylesheet" href="/static/style.css">
    {links}
  </head>
  <body>
    <nav>
      <a href="/">Home</a>
      <a href="/about">About</a>
      <a href="/card">Card</a>
    </nav>
    <main>
      {fragment}
    </main>
  </body>
</html>"#
    );
    Ok(Html(html))
}

async fn static_file(State(state): State<AppState>, Path(path): Path<String>) -> Response {
    let mut file_path = state.root.join("static");
    for segment in path.split('/') {
        if segment == ".." || segment.is_empty() {
            continue;
        }
        file_path.push(segment);
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(content) => {
            let mime = mime_guess_from_path(&file_path);
            ([("content-type", mime)], content).into_response()
        }
        Err(_) => axum::http::StatusCode::NOT_FOUND.into_response(),
    }
}

fn mime_guess_from_path(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("css") => "text/css",
        Some("js") => "application/javascript",
        Some("html") => "text/html",
        _ => "application/octet-stream",
    }
}

#[derive(Debug)]
struct AppError(insular::ViewEngineError);

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for AppError {}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Render error: {}", self.0),
        )
            .into_response()
    }
}

#[tokio::main]
async fn main() {
    let root = std::env::current_dir().expect("current directory");
    let engine = Arc::new(ViewEngine::load(&root).expect("load view engine"));
    let state = AppState { engine, root };

    let app = Router::new()
        .route("/", get(index))
        .route("/about", get(about))
        .route("/card", get(card))
        .route("/static/{*path}", get(static_file))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("bind");

    println!("Backend on http://127.0.0.1:3000/");
    axum::serve(listener, app).await.expect("serve");
}
