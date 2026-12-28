//! Filesystem watcher loop that rebuilds the dev site on changes.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use notify::{EventKind, RecursiveMode, Watcher};
use tokio::sync::{RwLock, broadcast};
use tokio::time::Instant;

use super::build::build;
use super::{DevEvent, DevState};

type WatcherFactory = fn(
    tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<notify::RecommendedWatcher>;

pub(super) fn make_watcher(
    notify_tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<notify::RecommendedWatcher> {
    notify::recommended_watcher(move |res| {
        let _ = notify_tx.blocking_send(res);
    })
}

pub(super) async fn watch_loop_with(
    state: Arc<RwLock<DevState>>,
    event_tx: broadcast::Sender<DevEvent>,
    create_watcher: WatcherFactory,
) -> ExitCode {
    let (notify_tx, mut notify_rx) =
        tokio::sync::mpsc::channel::<notify::Result<notify::Event>>(32);

    let dir = state.read().await.dir.clone();
    let mut watcher = match create_watcher(notify_tx) {
        Ok(w) => w,
        Err(err) => {
            eprintln!("error: cannot start file watcher: {err}");
            return ExitCode::FAILURE;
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
        "DESIGN.md",
    ];

    for name in paths {
        let path = dir.join(name);

        if !path.exists() {
            continue;
        }

        let mode = if path.is_dir() {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        let _ = watcher.watch(&path, mode);
    }

    let mut last_build = Instant::now() - Duration::from_secs(1);

    while let Some(res) = notify_rx.recv().await {
        process_watch_event(res, &state, &event_tx, &mut last_build).await;
    }

    ExitCode::SUCCESS
}

pub(super) async fn process_watch_event(
    res: notify::Result<notify::Event>,
    state: &Arc<RwLock<DevState>>,
    event_tx: &broadcast::Sender<DevEvent>,
    last_build: &mut Instant,
) {
    let Ok(event) = res else {
        return;
    };

    match event.kind {
        EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_) => {}
        _ => return,
    }

    if last_build.elapsed() < Duration::from_millis(200) {
        return;
    }
    *last_build = Instant::now();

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
            let message = err.to_string();
            {
                let mut s = state.write().await;
                s.last_error = Some(message.clone());
            }
            let _ = event_tx.send(DevEvent::Error(message));
        }
    }
}
