//! Filesystem watcher loop for the gallery server.

use std::path::PathBuf;

use notify::{EventKind, RecursiveMode, Watcher};
use tokio::sync::broadcast;
use tokio::time::{Duration, Instant};

use super::GalleryEvent;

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
    dir: PathBuf,
    event_tx: broadcast::Sender<GalleryEvent>,
    create_watcher: WatcherFactory,
) {
    let (notify_tx, mut notify_rx) =
        tokio::sync::mpsc::channel::<notify::Result<notify::Event>>(32);

    let mut watcher = match create_watcher(notify_tx) {
        Ok(w) => w,
        Err(err) => {
            eprintln!("error: cannot start file watcher: {err}");
            return;
        }
    };

    if dir.exists() {
        let _ = watcher.watch(&dir, RecursiveMode::Recursive);
    }

    let mut last_reload = Instant::now() - Duration::from_secs(1);

    while let Some(res) = notify_rx.recv().await {
        process_watch_event(res, &event_tx, &mut last_reload);
    }
}

pub(super) fn process_watch_event(
    res: notify::Result<notify::Event>,
    event_tx: &broadcast::Sender<GalleryEvent>,
    last_reload: &mut Instant,
) {
    let Ok(event) = res else {
        return;
    };

    match event.kind {
        EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_) => {}
        _ => return,
    }

    if last_reload.elapsed() < Duration::from_millis(200) {
        return;
    }
    *last_reload = Instant::now();

    let _ = event_tx.send(GalleryEvent::Reload);
}
