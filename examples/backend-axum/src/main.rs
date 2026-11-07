//! Example Axum server that renders insular pages and components at request
//! time through `insular::ViewEngine`.
//!
//! The server demonstrates the dynamic-backend path:
//!
//! * Pages are rendered through the shared `base` layout.
//! * Island components are hydrated with the insular island runtime.
//! * Salt bindings get a tree-shaken bundle served on demand.
//! * The `/card` endpoint returns just the component fragment when the request
//!   carries `X-Insular-Component: true`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use insular::{RenderMetadata, SaltUsage, Value, ViewEngine};
use tokio::sync::Mutex;

#[derive(Clone)]
struct AppState {
    engine: Arc<ViewEngine>,
    root: PathBuf,
    salt_bundles: Arc<Mutex<BTreeMap<String, SaltUsage>>>,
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

fn is_component(headers: &HeaderMap) -> bool {
    headers
        .get("X-Insular-Component")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn with_island_assets(
    state: &AppState,
    html: &str,
    meta: &RenderMetadata,
) -> Result<String, insular::ViewEngineError> {
    if meta.islands.is_empty() {
        return Ok(html.to_string());
    }

    let mut with_css = BTreeSet::new();
    let mut with_js = BTreeSet::new();
    for name in &meta.islands {
        if let Ok(assets) = state.engine.island_assets(name) {
            if assets.css.is_some() {
                with_css.insert(name.clone());
            }
            if assets.js.is_some() {
                with_js.insert(name.clone());
            }
        }
    }

    Ok(insular::site::island_assets::inject_island_assets(
        html,
        &meta.islands,
        &with_css,
        &with_js,
        "/islands/",
    ))
}

async fn inject_salt_bundle(
    state: &AppState,
    html: String,
    meta: &RenderMetadata,
) -> Result<String, insular::ViewEngineError> {
    if meta.salt.is_empty() {
        return Ok(html);
    }

    let hash = meta.salt.hash();
    let name = insular::site::salt_assets::bundle_name(&meta.salt);
    {
        let mut bundles = state.salt_bundles.lock().await;
        bundles.entry(hash).or_insert_with(|| meta.salt.clone());
    }

    Ok(insular::site::salt_assets::inject_salt_script(
        &html,
        &format!("/salt/{name}"),
    ))
}

async fn render_page(
    state: &AppState,
    name: &str,
    page_props: &BTreeMap<String, Value>,
) -> Result<String, insular::ViewEngineError> {
    let (html, meta) = state
        .engine
        .render_page_with_metadata(name, page_props, None)?;
    let html = with_island_assets(state, &html, &meta)?;
    inject_salt_bundle(state, html, &meta).await
}

async fn index(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let html = render_page(&state, "index", &props(r#"{"title":"Home"}"#)).await?;
    Ok(Html(html))
}

async fn about(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let html = render_page(
        &state,
        "about",
        &props(r#"{"title":"About","description":"This page is rendered by ViewEngine."}"#),
    )
    .await?;
    Ok(Html(html))
}

async fn demo(State(state): State<AppState>) -> Result<Html<String>, AppError> {
    let html = render_page(&state, "demo", &props(r#"{"title":"Demo"}"#)).await?;
    Ok(Html(html))
}

async fn card(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    if is_component(&headers) {
        let fragment = state
            .engine
            .render(
                "card",
                &props(
                    r#"{"title":"Hello","body":"This component was rendered by a backend endpoint."}"#,
                ),
            )
            .map_err(AppError)?;
        return Ok(Html(fragment).into_response());
    }

    let html = render_page(
        &state,
        "card",
        &props(r#"{"title":"Card","description":"A component rendered as a full page."}"#),
    )
    .await?;

    Ok(Html(html).into_response())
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
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn island_asset(State(state): State<AppState>, Path(path): Path<String>) -> Response {
    let runtime = insular::site::island_assets::RUNTIME_MODULES;
    if let Some((_, bytes)) = runtime.iter().find(|(name, _)| *name == path) {
        return (
            [("content-type", content_type_for_extension(&path))],
            bytes.to_vec(),
        )
            .into_response();
    }

    if let Some(name) = path.strip_suffix(".view.js") {
        match state.engine.island_view_js(name) {
            Ok(js) => {
                return ([("content-type", "application/javascript")], js).into_response();
            }
            Err(insular::ViewEngineError::NotFound { .. }) => {
                return StatusCode::NOT_FOUND.into_response();
            }
            Err(err) => return AppError(err).into_response(),
        }
    }

    let (name, ext) = match path.rsplit_once('.') {
        Some((name, ext)) => (name, ext),
        None => return StatusCode::NOT_FOUND.into_response(),
    };

    let Ok(assets) = state.engine.island_assets(name) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let file_path = match ext {
        "js" => assets.js,
        "css" => assets.css,
        _ => None,
    };

    let Some(file_path) = file_path else {
        return StatusCode::NOT_FOUND.into_response();
    };

    match tokio::fs::read_to_string(&file_path).await {
        Ok(content) => (
            [("content-type", content_type_for_extension(&path))],
            content,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn salt_bundle(
    State(state): State<AppState>,
    Path(hash): Path<String>,
) -> Result<Response, AppError> {
    let usage = {
        let bundles = state.salt_bundles.lock().await;
        bundles.get(&hash).cloned()
    };

    let Some(usage) = usage else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    let bundle = state.engine.salt_bundle(&usage);
    Ok(([("content-type", "application/javascript")], bundle).into_response())
}

fn mime_guess_from_path(path: &std::path::Path) -> &'static str {
    content_type_for_extension(path.extension().and_then(|e| e.to_str()).unwrap_or("bin"))
}

fn content_type_for_extension(ext_or_path: &str) -> &'static str {
    let ext = ext_or_path
        .rsplit_once('.')
        .map(|(_, e)| e)
        .unwrap_or(ext_or_path);
    match ext {
        "css" => "text/css",
        "js" => "application/javascript",
        "html" => "text/html",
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

impl From<insular::ViewEngineError> for AppError {
    fn from(err: insular::ViewEngineError) -> Self {
        AppError(err)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Render error: {}", self.0),
        )
            .into_response()
    }
}

#[tokio::main]
async fn main() {
    let root = std::env::current_dir().expect("current directory");
    let engine = Arc::new(ViewEngine::load(&root).expect("load view engine"));
    let state = AppState {
        engine,
        root,
        salt_bundles: Arc::new(Mutex::new(BTreeMap::new())),
    };

    let app = Router::new()
        .route("/", get(index))
        .route("/about", get(about))
        .route("/demo", get(demo))
        .route("/card", get(card))
        .route("/islands/{*path}", get(island_asset))
        .route("/salt/{hash}", get(salt_bundle))
        .route("/static/{*path}", get(static_file))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .expect("bind");

    println!("Backend on http://127.0.0.1:3000/");
    axum::serve(listener, app).await.expect("serve");
}
