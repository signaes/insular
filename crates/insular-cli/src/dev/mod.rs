//! The `insular dev` command.

mod build;
mod handlers;
mod watch;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use axum::{Extension, Router, routing::get};
use tokio::sync::{RwLock, broadcast};

use crate::output::Output;

use build::initial_build;
use handlers::{overlay_script_handler, sse_handler, static_handler};
use watch::{make_watcher, watch_loop_with};

/// Shared dev server state.
pub(super) struct DevState {
    pub(super) dir: PathBuf,
    pub(super) out: PathBuf,
    pub(super) last_error: Option<String>,
}

/// Events broadcast to connected browsers.
#[derive(Clone)]
pub(super) enum DevEvent {
    Reload,
    Error(String),
    Clear,
}

/// Run `insular dev`.
pub fn run(dir: &Path, port: u16, open: bool, no_serve: bool, output: Output) -> ExitCode {
    run_with_runtime(
        dir,
        port,
        open,
        no_serve,
        output,
        tokio::runtime::Runtime::new,
    )
}

fn run_with_runtime(
    dir: &Path,
    port: u16,
    open: bool,
    no_serve: bool,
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
    runtime.block_on(run_async(dir, port, open, no_serve, output))
}

async fn run_async(dir: &Path, port: u16, open: bool, no_serve: bool, output: Output) -> ExitCode {
    let out = dir.join("dist");
    let state = Arc::new(RwLock::new(DevState {
        dir: dir.to_path_buf(),
        out: out.clone(),
        last_error: None,
    }));

    let (event_tx, _event_rx) = broadcast::channel::<DevEvent>(16);

    if let Err(err) = initial_build(&state, output).await {
        output.error(&err.to_string());
        return ExitCode::FAILURE;
    }

    let watcher_state = state.clone();
    let watcher_tx = event_tx.clone();

    if no_serve {
        return watch_loop_with(watcher_state, watcher_tx, make_watcher).await;
    }

    tokio::spawn(watch_loop_with(watcher_state, watcher_tx, make_watcher));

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

    maybe_open(open, &url, browser_command());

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

/// Open `url` with `command` when `open` is set.
pub(crate) fn maybe_open(open: bool, url: &str, command: &str) {
    if !open {
        return;
    }
    let _ = spawn_browser(url, command);
}

pub(crate) fn browser_command() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "open"
    }
    #[cfg(target_os = "linux")]
    {
        "xdg-open"
    }
    #[cfg(target_os = "windows")]
    {
        "cmd"
    }
}

fn spawn_browser(url: &str, command: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut process = std::process::Command::new(command);

    #[cfg(target_os = "windows")]
    {
        process.args(["/C", "start", url]);
    }
    #[cfg(not(target_os = "windows"))]
    {
        process.arg(url);
    }

    process.spawn()?;
    Ok(())
}
