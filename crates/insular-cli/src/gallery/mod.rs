//! The `insular gallery` command.
//!
//! Serves a storybook-like browser UI for a directory of components. Components
//! may be flat `.html` files or directories (`<name>/<name>.html`). Each
//! component is rendered with props from sibling `.preview.json` files, and
//! the browser reloads automatically when any file changes.

mod assets;
mod component;
mod handlers;
mod pages;
mod preview;
mod styles;
mod util;
mod variant;
mod watch;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use axum::{Extension, Router, routing::get};
use tokio::sync::{RwLock, broadcast};

use component::component_handler;
use handlers::{
    bridge_handler, css_handler, index_handler, island_asset_handler, overlay_script_handler,
    raw_handler, sse_handler,
};
use insular::site::{motion_assets, salt_assets};
use watch::{WatcherFactory, make_watcher, start_watcher};

use crate::output::Output;

/// Events broadcast to connected browsers.
#[derive(Clone)]
pub(super) enum GalleryEvent {
    /// Instruct the browser to reload the page.
    Reload,
}

/// Shared state for the gallery server.
#[derive(Clone)]
pub(super) struct GalleryState {
    /// Root components directory being served.
    pub(super) dir: Arc<PathBuf>,

    /// Cached island assets generated for the current component preview.
    pub(super) assets: Arc<RwLock<BTreeMap<String, IslandAsset>>>,
}

impl GalleryState {
    pub(super) fn new(dir: &Path) -> Self {
        Self {
            dir: Arc::new(dir.to_path_buf()),
            assets: Arc::new(RwLock::new(BTreeMap::new())),
        }
    }
}

/// A cached island asset served from `/__gallery_islands/`.
pub(super) struct IslandAsset {
    /// Asset bytes.
    pub(super) content: Vec<u8>,

    /// HTTP `Content-Type` for the asset.
    pub(super) content_type: &'static str,
}

/// Rendered preview for a single component, produced synchronously so that the
/// async handler never holds non-`Send` template analyzer state across await.
pub(super) struct ComponentPreview {
    /// Full HTML document for the component preview page.
    pub(super) html: String,

    /// Island names found in the rendered preview.
    pub(super) names: BTreeSet<String>,

    /// Generated `<name>.view.js` modules ready to cache.
    pub(super) generated_assets: Vec<(String, Vec<u8>, &'static str)>,

    /// Sibling `.css` / `.js` assets already loaded into memory.
    pub(super) sibling_assets: Vec<(String, Vec<u8>, &'static str)>,

    /// Diagnostic messages from asset generation.
    pub(super) asset_diagnostics: Vec<String>,

    /// Salt feature usage extracted from the rendered preview HTML.
    pub(super) salt_usage: salt_assets::SaltUsage,

    /// Motion feature usage extracted from the rendered preview HTML.
    pub(super) motion_usage: motion_assets::MotionUsage,

    /// Motion declaration rules collected from the rendered preview HTML.
    pub(super) motion_styles: motion_assets::MotionStyles,
}

/// Run `insular gallery` against a components directory.
pub fn run(dir: &Path, port: u16, open: bool, output: Output) -> ExitCode {
    run_with_runtime(dir, port, open, output, tokio::runtime::Runtime::new)
}

fn run_with_runtime(
    dir: &Path,
    port: u16,
    open: bool,
    output: Output,
    create_runtime: fn() -> std::io::Result<tokio::runtime::Runtime>,
) -> ExitCode {
    let runtime = match create_runtime() {
        Ok(runtime) => runtime,
        Err(err) => {
            output.error(&format!("cannot start async runtime: {err}"));
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run_async(dir, port, open, output))
}

async fn run_async(dir: &Path, port: u16, open: bool, output: Output) -> ExitCode {
    run_async_with(dir, port, open, output, make_watcher).await
}

async fn run_async_with(
    dir: &Path,
    port: u16,
    open: bool,
    output: Output,
    create_watcher: WatcherFactory,
) -> ExitCode {
    let (event_tx, _event_rx) = broadcast::channel::<GalleryEvent>(16);

    let watcher = match start_watcher(dir, create_watcher) {
        Ok(watcher) => watcher,
        Err(err) => {
            output.error(&err.to_string());
            return ExitCode::FAILURE;
        }
    };
    let watcher_tx = event_tx.clone();
    tokio::spawn(watcher.run(watcher_tx));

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

    crate::dev::maybe_open(open, &url, crate::dev::browser_command());

    let server: std::pin::Pin<Box<dyn std::future::Future<Output = std::io::Result<()>> + Send>> =
        Box::pin(std::future::IntoFuture::into_future(axum::serve(
            listener, app,
        )));
    finish_server(server, output).await
}

async fn finish_server(
    server: std::pin::Pin<Box<dyn std::future::Future<Output = std::io::Result<()>> + Send>>,
    output: Output,
) -> ExitCode {
    match server.await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output.error(&format!("server failed: {err}"));
            ExitCode::FAILURE
        }
    }
}
