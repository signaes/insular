//! The `insular gallery` command.
//!
//! Serves a storybook-like browser UI for a directory of components. Components
//! may be flat `.html` files or directories (`<name>/<name>.html`). Each
//! component is rendered with props from sibling `.preview.json` files, and
//! the browser reloads automatically when any file changes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use axum::{
    Extension, Router,
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{Response, StatusCode, header},
    response::sse::{Event, Sse},
    routing::get,
};
use futures_util::stream::StreamExt as _;
use insular_core::{Props, Slots, Template, TemplateError, Value};
use notify::{EventKind, RecursiveMode, Watcher};
use tokio::sync::{RwLock, broadcast};
use tokio::time::{Duration, Instant};

use crate::output::Output;
use insular::site::{island_assets, salt_assets};

/// Events broadcast to connected browsers.
#[derive(Clone)]
enum GalleryEvent {
    /// Instruct the browser to reload the page.
    Reload,
}

/// Shared state for the gallery server.
#[derive(Clone)]
struct GalleryState {
    /// Root components directory being served.
    dir: Arc<PathBuf>,

    /// Cached island assets generated for the current component preview.
    assets: Arc<RwLock<BTreeMap<String, IslandAsset>>>,
}

impl GalleryState {
    fn new(dir: &Path) -> Self {
        Self {
            dir: Arc::new(dir.to_path_buf()),
            assets: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }
}

/// A cached island asset served from `/__gallery_islands/`.
struct IslandAsset {
    /// Asset bytes.
    content: Vec<u8>,

    /// HTTP `Content-Type` for the asset.
    content_type: &'static str,
}

/// Rendered preview for a single component, produced synchronously so that the
/// async handler never holds non-`Send` template analyzer state across await.
struct ComponentPreview {
    /// Full HTML document for the component preview page.
    html: String,

    /// Island names found in the rendered preview.
    names: BTreeSet<String>,

    /// Generated `<name>.view.js` modules ready to cache.
    generated_assets: Vec<(String, Vec<u8>, &'static str)>,

    /// Sibling `.css` / `.js` assets already loaded into memory.
    sibling_assets: Vec<(String, Vec<u8>, &'static str)>,

    /// Diagnostic messages from asset generation.
    asset_diagnostics: Vec<String>,

    /// Salt feature usage extracted from the rendered preview HTML.
    salt_usage: salt_assets::SaltUsage,
}

use insular::site::components::ComponentEntry;

/// Run `insular gallery` against a components directory.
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
    let (event_tx, _event_rx) = broadcast::channel::<GalleryEvent>(16);

    let watcher_dir = dir.to_path_buf();
    let watcher_tx = event_tx.clone();
    tokio::spawn(async move {
        watch_loop(&watcher_dir, watcher_tx).await;
    });

    let state = GalleryState::new(dir);

    let app = Router::new()
        .route("/__gallery_events__", get(sse_handler))
        .route("/__gallery_overlay__", get(overlay_script_handler))
        .route("/__gallery_islands/{*path}", get(island_asset_handler))
        .route("/__gallery_bridge/{*path}", get(bridge_handler))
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
            output.error(&format!("cannot bind to port {port}: {err}"));
            return ExitCode::FAILURE;
        }
    };

    let url = format!("http://127.0.0.1:{port}/");
    output.print_text(&format!("Gallery on {url}"));

    if open {
        let _ = crate::dev::open_browser(&url);
    }

    let server = axum::serve(listener, app);
    if let Err(err) = server.await {
        output.error(&format!("server failed: {err}"));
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
async fn index_handler(State(state): State<GalleryState>) -> Response<Body> {
    let components = insular::site::components::discover(&state.dir);
    let grouped = group_components(&state.dir, &components);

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
                let relative =
                    insular::site::components::relative_path(&state.dir, &component.html_path)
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
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
    Query(params): Query<std::collections::BTreeMap<String, String>>,
) -> Response<Body> {
    let file_path = state.dir.join(&path);
    if !file_path.starts_with(state.dir.as_path()) {
        return forbidden_response();
    }

    if !file_path.exists() || file_path.extension().and_then(|s| s.to_str()) != Some("html") {
        return not_found_response();
    }

    let theme = params.get("theme").cloned();
    let themes = discover_themes(&state.dir);
    let preview =
        render_component_preview(&state.dir, &file_path, &path, theme.as_deref(), &themes);
    let mut html = preview.html;
    let mut generated_assets = preview.generated_assets;
    let sibling_assets = preview.sibling_assets;
    let asset_diagnostics = preview.asset_diagnostics;

    let mut with_css: BTreeSet<String> = BTreeSet::new();
    let mut with_js: BTreeSet<String> = BTreeSet::new();

    for (name, bytes, content_type) in sibling_assets {
        if content_type == "text/css" {
            with_css.insert(name.clone());
        } else {
            with_js.insert(name.clone());
        }
        generated_assets.push((
            format!(
                "{name}.{}",
                if content_type == "text/css" {
                    "css"
                } else {
                    "js"
                }
            ),
            bytes,
            content_type,
        ));
    }

    if !preview.names.is_empty() {
        for (file, bytes) in island_assets::RUNTIME_MODULES {
            generated_assets.push((
                (*file).to_string(),
                bytes.to_vec(),
                "application/javascript",
            ));
        }
    }

    if !preview.salt_usage.is_empty() {
        let salt_bundle = salt_assets::generate_bundle(&preview.salt_usage);
        let salt_script = format!(
            "<script type=\"module\">{}</script>",
            escape_inline_script(&salt_bundle)
        );
        let body_lower = html.to_ascii_lowercase();
        if let Some(pos) = body_lower.find("</body>") {
            html.insert_str(pos, &salt_script);
        } else {
            html.push_str(&salt_script);
        }
    }

    {
        let assets = state.assets.clone();
        let mut guard = assets.write().await;
        for (asset_path, content, content_type) in generated_assets {
            guard.insert(
                asset_path,
                IslandAsset {
                    content,
                    content_type,
                },
            );
        }
    }

    if !asset_diagnostics.is_empty() {
        let mut diagnostic_section = String::from(
            "<section class=\"variant\"><h2>Diagnostics</h2><pre class=\"diagnostic\">",
        );
        for message in asset_diagnostics {
            diagnostic_section.push_str(&html_escape(&format!("{message}\n")));
        }
        diagnostic_section.push_str("</pre></section>");

        let insert_pos = html
            .to_ascii_lowercase()
            .find("</main>")
            .unwrap_or(html.len());
        html.insert_str(insert_pos, &diagnostic_section);
    }

    if !preview.names.is_empty() {
        html = island_assets::inject_island_assets(
            &html,
            &preview.names,
            &with_css,
            &with_js,
            "/__gallery_islands/",
        );
    }

    Response::builder()
        .header(header::CONTENT_TYPE, "text/html")
        .body(Body::from(html))
        .unwrap()
}

/// Serve the raw source of a component.
async fn raw_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = state.dir.join(&path);
    if !file_path.starts_with(state.dir.as_path()) {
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
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let file_path = state.dir.join(&path);
    if !file_path.starts_with(state.dir.as_path()) {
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

/// Serve a bridge test partial from the `bridge/` directory.
async fn bridge_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let bridge_dir = state.dir.join("bridge");
    let file_path = bridge_dir.join(&path);
    if !file_path.starts_with(bridge_dir.as_path()) {
        return forbidden_response();
    }

    match tokio::fs::read_to_string(&file_path).await {
        Ok(source) => Response::builder()
            .header(header::CONTENT_TYPE, "text/html")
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

/// Serve a generated island asset from the in-memory cache.
async fn island_asset_handler(
    State(state): State<GalleryState>,
    AxumPath(path): AxumPath<String>,
) -> Response<Body> {
    let assets = state.assets.read().await;

    let Some(asset) = assets.get(&path) else {
        return not_found_response();
    };

    Response::builder()
        .header(header::CONTENT_TYPE, asset.content_type)
        .body(Body::from(asset.content.clone()))
        .unwrap()
}

/// Render one variant section, including its name, props summary, and output.
///
/// When `self_island` is provided, the rendered preview is wrapped in a
/// `data-insular-island` container so the client-side runtime can hydrate it.
fn render_variant_section(
    template: &Template,
    name: Option<String>,
    props: &Props,
    self_island: Option<&str>,
) -> String {
    let title = match &name {
        Some(n) => format!("Variant: {n}"),
        None => "Default variant".to_string(),
    };

    let mut section = String::from("<section class=\"variant\">");
    section.push_str(&format!("<h2>{}</h2>\n", html_escape(&title)));

    let rendered = template.render(props, &Slots::default());
    let preview = match self_island {
        Some(island) => {
            let props_json = insular_core::json::encode(&Value::Map(props.clone()));
            format!(
                "<div data-insular-island=\"{island}\" data-insular-props='{props_json}'>{rendered}</div>"
            )
        }
        None => rendered,
    };

    section.push_str("<div class=\"preview\">");
    section.push_str(&preview);
    section.push_str("</div>\n");

    section.push_str("<details><summary>Props</summary><pre class=\"props\">");
    section.push_str(&html_escape(&insular_core::json::encode(&Value::Map(
        props.clone(),
    ))));
    section.push_str("</pre></details>\n");

    section.push_str("</section>\n");
    section
}

/// A cached asset: file name, bytes, and HTTP content type.
type CachedAsset = (String, Vec<u8>, &'static str);

/// Read a file from disk into bytes, returning a diagnostic on failure.
fn read_asset(path: &std::path::Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|err| format!("cannot read `{}`: {err}", path.display()))
}

/// Read a JavaScript file verbatim, or compile a TypeScript sibling to JS first.
fn compile_or_read_js(
    asset: &insular::site::component_assets::SiblingJs,
) -> Result<Vec<u8>, String> {
    match asset {
        insular::site::component_assets::SiblingJs::JavaScript(path) => read_asset(path),
        insular::site::component_assets::SiblingJs::TypeScript(path) => {
            let source = std::fs::read_to_string(path)
                .map_err(|err| format!("cannot read `{}`: {err}", path.display()))?;
            insular::ts_compile::compile_typescript_to_javascript(&source, path)
                .map(|js| js.into_bytes())
                .map_err(|err| format!("cannot compile `{}`: {err}", path.display()))
        }
    }
}

/// Synchronously plan the island assets needed for a rendered preview page.
///
/// The returned tuple contains:
/// 1. generated view modules (`<name>.view.js`) ready to cache;
/// 2. sibling assets already loaded into memory (`<name>.css`/`<name>.js`);
/// 3. diagnostic messages for problems that do not prevent rendering.
///
/// This work is intentionally synchronous so that the `Rc<ComponentDef>`
/// references inside the analyzed template never cross an await point in the
/// async handler, keeping the handler future `Send`.
fn plan_island_assets(
    template: &Template,
    names: &BTreeSet<String>,
) -> (Vec<CachedAsset>, Vec<CachedAsset>, Vec<String>) {
    let defs = island_assets::collect_island_defs(template.analyzed());
    let mut generated = Vec::new();
    let mut sibling_assets = Vec::new();
    let mut diagnostics = Vec::new();

    for name in names {
        let Some(def) = defs.get(name) else {
            continue;
        };

        match island_assets::generate_view(&def.template) {
            Ok(js) => {
                generated.push((
                    format!("{name}.view.js"),
                    js.into_bytes(),
                    "application/javascript",
                ));
            }
            Err(err) => {
                diagnostics.push(format!(
                    "cannot generate JS view for island `{name}`: {err}"
                ));
                continue;
            }
        }

        let (css, js) = island_assets::island_sibling_assets(&def.path);
        if let Some(css_asset) = css {
            match read_asset(&css_asset) {
                Ok(bytes) => sibling_assets.push((name.clone(), bytes, "text/css")),
                Err(err) => diagnostics.push(err),
            }
        }
        if let Some(js_asset) = js {
            match compile_or_read_js(&js_asset) {
                Ok(bytes) => sibling_assets.push((name.clone(), bytes, "application/javascript")),
                Err(err) => diagnostics.push(err),
            }
        }
    }

    (generated, sibling_assets, diagnostics)
}

/// Render a component preview document and plan the island assets it needs.
///
/// This is a synchronous helper so that `insular::Template` (which contains
/// `Rc<ComponentDef>`) never lives inside the async handler future.
fn render_component_preview(
    dir: &Path,
    file_path: &Path,
    path: &str,
    selected_theme: Option<&str>,
    themes: &[(String, String)],
) -> ComponentPreview {
    let variants = insular::site::components::list_preview_variants(file_path);
    let relative = path.replace('\\', "/");
    let group = insular::site::components::component_group(&relative);

    let css_path = file_path.with_extension("css");
    let css_link = if css_path.is_file() {
        format!(
            "<link rel=\"stylesheet\" href=\"/css/{relative}\">\n",
            relative = insular::site::components::relative_path(dir, &css_path).unwrap_or_default()
        )
    } else {
        String::new()
    };

    let self_island = island_assets::island_name_for(file_path)
        .filter(|_| file_path.with_extension("js").is_file());

    let mut body = String::new();
    let mut diagnostics_html = String::new();

    let template = match Template::parse_file(file_path) {
        Ok(template) => Some(template),
        Err(TemplateError { diagnostics }) => {
            diagnostics_html.push_str(
                "<section class=\"variant\"><h2>Diagnostics</h2><pre class=\"diagnostic\">",
            );
            for diagnostic in diagnostics {
                diagnostics_html.push_str(&html_escape(&format!(
                    "{}:{}:{}: {}\n",
                    diagnostic.path.display(),
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message
                )));
            }
            diagnostics_html.push_str("</pre></section>");
            None
        }
    };

    if let Some(template) = &template {
        if variants.is_empty() {
            body.push_str(&render_variant_section(
                template,
                None,
                &BTreeMap::new(),
                self_island.as_deref(),
            ));
        } else {
            for variant in variants {
                body.push_str(&render_variant_section(
                    template,
                    variant.name,
                    &variant.props,
                    self_island.as_deref(),
                ));
            }
        }
    }

    body.push_str(&diagnostics_html);

    let theme_link = selected_theme
        .and_then(|stem| themes.iter().find(|(s, _)| s == stem))
        .map(|(_, relative)| format!("<link rel=\"stylesheet\" href=\"/css/{relative}\">\n"))
        .unwrap_or_default();

    let theme_attrs = selected_theme
        .map(|stem| format!(" data-theme=\"{}\"", html_escape(stem)))
        .unwrap_or_default();

    let theme_toolbar = if themes.is_empty() {
        String::new()
    } else {
        let mut options = String::from("<option value=\"\">Theme: default</option>\n");
        for (stem, _) in themes {
            let selected = if selected_theme == Some(stem.as_str()) {
                " selected"
            } else {
                ""
            };
            options.push_str(&format!(
                "<option value=\"{}\"{selected}>{}</option>\n",
                html_escape(stem),
                html_escape(stem)
            ));
        }
        format!(
            "<form class=\"theme-toolbar\"><label>Theme \
\
             <select onchange=\"window.location.search = this.value ? `?theme=${{this.value}}` : ''\">\n\
             {options}</select></label></form>\n"
        )
    };

    let mut html = String::from("<!DOCTYPE html><html lang=\"en\"");
    html.push_str(&theme_attrs);
    html.push_str(
        "><head><meta charset=\"utf-8\">\
         <title>Component Gallery</title><style>",
    );
    html.push_str(GALLERY_CSS);
    html.push_str("</style>");
    html.push_str(&css_link);
    html.push_str(&theme_link);
    html.push_str("</head><body><header>");
    html.push_str(&format!(
        "<nav><a href=\"/\">Gallery</a> / <span>{}</span></nav>\n",
        html_escape(&relative)
    ));
    html.push_str(&theme_toolbar);
    html.push_str(&format!("<h1>{}</h1>", html_escape(&relative)));
    html.push_str(&format!(
        "<p class=\"meta\">group: {} · <a href=\"/raw/{relative}\">raw source</a></p>\n",
        html_escape(&group)
    ));
    html.push_str("</header><main>\n");
    html.push_str(&body);
    html.push_str("</main><script src=\"/__gallery_overlay__\"></script></body></html>");

    let names = island_assets::collect_island_names(&html);
    let (mut generated_assets, mut sibling_assets, mut asset_diagnostics) =
        (Vec::new(), Vec::new(), Vec::new());

    if let Some(ref template) = template {
        let (generated, reads, diagnostics) = plan_island_assets(template, &names);
        generated_assets.extend(generated);
        sibling_assets.extend(reads);
        asset_diagnostics.extend(diagnostics);
    }

    if let Some(template) = template {
        if let Some(ref name) = self_island {
            match island_assets::generate_view(template.analyzed()) {
                Ok(js) => {
                    generated_assets.push((
                        format!("{name}.view.js"),
                        js.into_bytes(),
                        "application/javascript",
                    ));
                }
                Err(err) => {
                    asset_diagnostics.push(format!(
                        "cannot generate JS view for self-island `{name}`: {err}"
                    ));
                }
            }

            let (css, js) = island_assets::island_sibling_assets(file_path);
            if let Some(css_asset) = css {
                match read_asset(&css_asset) {
                    Ok(bytes) => sibling_assets.push((name.clone(), bytes, "text/css")),
                    Err(err) => asset_diagnostics.push(err),
                }
            }
            if let Some(js_asset) = js {
                match compile_or_read_js(&js_asset) {
                    Ok(bytes) => {
                        sibling_assets.push((name.clone(), bytes, "application/javascript"))
                    }
                    Err(err) => asset_diagnostics.push(err),
                }
            }
        }
    }

    let salt_usage = salt_assets::collect_usage(&html);

    ComponentPreview {
        html,
        names,
        generated_assets,
        sibling_assets,
        asset_diagnostics,
        salt_usage,
    }
}

/// Discover CSS theme files under `<root>/themes/`.
///
/// Returns a list of `(stem, root-relative path)` pairs sorted by path.
pub(crate) fn discover_themes(root: &Path) -> Vec<(String, String)> {
    let themes_dir = root.join("themes");
    if !themes_dir.is_dir() {
        return Vec::new();
    }

    let mut themes = Vec::new();
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(&themes_dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension().and_then(|e| e.to_str()) == Some("css")
                && !p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.starts_with('.'))
        })
        .collect();
    entries.sort();

    for path in entries {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let relative = insular::site::components::relative_path(root, &path).unwrap_or_default();
        themes.push((stem, relative));
    }

    themes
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

/// Escape a JavaScript payload so it can be embedded inside an inline
/// `<script>` element without being interpreted as HTML markup.
///
/// The only sequences that can break out of a script block are `</script>`
/// (case-insensitive) and `<!--`; escaping them is sufficient because the
/// browser's HTML parser runs before the JS parser.
pub(crate) fn escape_inline_script(js: &str) -> String {
    let lower = js.to_ascii_lowercase();
    let mut out = String::with_capacity(js.len());
    let mut i = 0;
    while i < js.len() {
        if lower[i..].starts_with("</script>") {
            out.push_str("<\\/script>");
            i += "</script>".len();
        } else if lower[i..].starts_with("<!--") {
            out.push_str("<\\!--");
            i += "<!--".len();
        } else {
            let c = js[i..].chars().next().expect("non-empty substring");
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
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
.theme-toolbar { margin: 0.75rem 0; }
.theme-toolbar label { display: inline-flex; align-items: center; gap: 0.5rem; color: var(--muted); font-size: 0.875rem; }
.theme-toolbar select { font: inherit; padding: 0.25rem 0.5rem; border: 1px solid var(--border); border-radius: 0.25rem; background: var(--bg); color: var(--fg); }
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
    use std::collections::BTreeMap;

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

        let response = index_handler(State(GalleryState::new(&dir))).await;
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
            State(GalleryState::new(&dir)),
            AxumPath("button.html".to_string()),
            Query(BTreeMap::new()),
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
            State(GalleryState::new(&dir)),
            AxumPath("missing.html".to_string()),
            Query(BTreeMap::new()),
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
            State(GalleryState::new(&dir)),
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
            State(GalleryState::new(&dir)),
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
            State(GalleryState::new(&dir)),
            AxumPath("button.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/button.css\">"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn discover_themes_finds_css_files() {
        let dir = temp_dir();
        write_file(&dir.join("themes/acme.css"), ":root{--a:1}");
        write_file(&dir.join("themes/branding.css"), ":root{--b:2}");
        write_file(&dir.join("themes/README.md"), "notes");

        let themes = discover_themes(&dir);
        assert_eq!(themes.len(), 2);
        assert_eq!(themes[0].0, "acme");
        assert_eq!(themes[1].0, "branding");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_shows_theme_toolbar() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Hi</button>");
        write_file(&dir.join("themes/acme.css"), ":root{--a:1}");
        write_file(&dir.join("themes/branding.css"), ":root{--b:2}");

        let response = component_handler(
            State(GalleryState::new(&dir)),
            AxumPath("button.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("<form class=\"theme-toolbar\">"));
        assert!(text.contains("value=\"acme\""));
        assert!(text.contains("value=\"branding\""));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_applies_selected_theme() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>Hi</button>");
        write_file(&dir.join("themes/acme.css"), ":root{--a:1}");

        let mut params = BTreeMap::new();
        params.insert("theme".to_string(), "acme".to_string());
        let response = component_handler(
            State(GalleryState::new(&dir)),
            AxumPath("button.html".to_string()),
            Query(params),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("data-theme=\"acme\""));
        assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/themes/acme.css\">"));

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
            State(GalleryState::new(&dir)),
            AxumPath("button/button.html".to_string()),
            Query(BTreeMap::new()),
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
    async fn component_handler_renders_aliased_nested_component() {
        let dir = temp_dir();
        write_file(
            &dir.join("shadcn/badge/badge.html"),
            "<span class=\"badge\">{{ label }}</span>",
        );
        write_file(
            &dir.join("aliased-demo/aliased-demo.html"),
            "<link rel=\"insular-import\" href=\"../shadcn/badge/badge.html\" as=\"shadcn-badge\"><shadcn-badge label=\"Aliased\"></shadcn-badge>",
        );

        let response = component_handler(
            State(GalleryState::new(&dir)),
            AxumPath("aliased-demo/aliased-demo.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(
            text.contains(
                "<span class=\"badge\" data-insular-component=\"shadcn-badge\">Aliased</span>"
            ),
            "aliased import was not resolved; body was:\n{text}"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_renders_aliased_nested_component_with_relative_dir() {
        let rel = std::path::Path::new("target/gallery-test-rel");
        let _ = std::fs::remove_dir_all(rel);
        write_file(
            &rel.join("shadcn/badge/badge.html"),
            "<span class=\"badge\">{{ label }}</span>",
        );
        write_file(
            &rel.join("aliased-demo/aliased-demo.html"),
            "<link rel=\"insular-import\" href=\"../shadcn/badge/badge.html\" as=\"shadcn-badge\"><shadcn-badge label=\"Aliased\"></shadcn-badge>",
        );

        let response = component_handler(
            State(GalleryState::new(rel)),
            AxumPath("aliased-demo/aliased-demo.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(
            text.contains(
                "<span class=\"badge\" data-insular-component=\"shadcn-badge\">Aliased</span>"
            ),
            "aliased import was not resolved with relative dir; body was:\n{text}"
        );

        std::fs::remove_dir_all(rel).ok();
    }

    #[tokio::test]
    async fn component_handler_links_directory_component_css() {
        let dir = temp_dir();
        write_file(&dir.join("button/button.html"), "<button>Hi</button>");
        write_file(&dir.join("button/button.css"), "button { color: red; }");

        let response = component_handler(
            State(GalleryState::new(&dir)),
            AxumPath("button/button.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("<link rel=\"stylesheet\" href=\"/css/button/button.css\">"));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn component_handler_wraps_self_island_preview() {
        let dir = temp_dir();
        write_file(
            &dir.join("button/button.html"),
            "<button>{{ label }}</button>",
        );
        write_file(
            &dir.join("button/button.js"),
            "export default { init: () => [{}, { tag: 'none' }] };\n",
        );
        write_file(
            &dir.join("button/button.preview.json"),
            r#"{"label":"click"}"#,
        );

        let state = GalleryState::new(&dir);
        let response = component_handler(
            State(state.clone()),
            AxumPath("button/button.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);

        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();

        assert!(text.contains(r#"<div data-insular-island="button""#));
        assert!(text.contains(r#"data-insular-props='{"label":"click"}'"#));
        assert!(text.contains(r#"src="/__gallery_islands/button.js""#));
        assert!(text.contains(r#"mountAll(document, document, "/__gallery_islands/")"#));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn island_asset_handler_serves_generated_assets() {
        let dir = temp_dir();
        write_file(
            &dir.join("button/button.html"),
            "<button>{{ label }}</button>",
        );
        write_file(
            &dir.join("button/button.js"),
            "export default { init: () => [{}, { tag: 'none' }] };\n",
        );
        write_file(
            &dir.join("button/button.preview.json"),
            r#"{"label":"click"}"#,
        );

        let state = GalleryState::new(&dir);
        let _ = component_handler(
            State(state.clone()),
            AxumPath("button/button.html".to_string()),
            Query(BTreeMap::new()),
        )
        .await;

        let runtime =
            island_asset_handler(State(state.clone()), AxumPath("runtime.js".to_string())).await;
        assert_eq!(runtime.status(), StatusCode::OK);
        let runtime_body = to_bytes(runtime.into_body(), usize::MAX).await.unwrap();
        let runtime_text = String::from_utf8(runtime_body.to_vec()).unwrap();
        assert!(runtime_text.contains("export") || runtime_text.contains("mountAll"));

        let island =
            island_asset_handler(State(state.clone()), AxumPath("island.js".to_string())).await;
        assert_eq!(island.status(), StatusCode::OK);
        let island_body = to_bytes(island.into_body(), usize::MAX).await.unwrap();
        assert!(
            String::from_utf8(island_body.to_vec())
                .unwrap()
                .contains("mountAll")
        );

        let view =
            island_asset_handler(State(state.clone()), AxumPath("button.view.js".to_string()))
                .await;
        assert_eq!(view.status(), StatusCode::OK);
        let view_body = to_bytes(view.into_body(), usize::MAX).await.unwrap();
        assert!(
            String::from_utf8(view_body.to_vec())
                .unwrap()
                .contains("export default function view")
        );

        let module = island_asset_handler(State(state), AxumPath("button.js".to_string())).await;
        assert_eq!(module.status(), StatusCode::OK);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn island_asset_handler_returns_404_for_unknown() {
        let dir = temp_dir();
        let state = GalleryState::new(&dir);

        let response = island_asset_handler(State(state), AxumPath("missing.js".to_string())).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        std::fs::remove_dir_all(&dir).ok();
    }
}
