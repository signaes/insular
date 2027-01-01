//! Filesystem watcher loop for the gallery server.

use std::fmt;
use std::path::{Path, PathBuf};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::broadcast;
use tokio::time::{Duration, Instant};

use super::GalleryEvent;

const NOTIFY_CHANNEL_CAPACITY: usize = 32;

pub(super) trait PathWatcher: Send {
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()>;
}

struct NotifyWatcher(RecommendedWatcher);

impl PathWatcher for NotifyWatcher {
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()> {
        self.0.watch(path, mode)
    }
}

pub(super) type WatcherFactory = fn(
    tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn PathWatcher>>;

/// Error setting up the gallery filesystem watcher.
#[derive(Debug)]
pub(super) enum WatchError {
    /// The platform watcher could not be created.
    Start(notify::Error),

    /// A path could not be registered with the watcher.
    Register {
        /// Path that failed to register.
        path: PathBuf,
        /// Underlying watcher error.
        source: notify::Error,
    },
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(err) => write!(f, "cannot start file watcher: {err}"),
            Self::Register { path, source } => {
                write!(f, "cannot watch {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for WatchError {}

pub(super) struct GalleryWatcher {
    notify_rx: tokio::sync::mpsc::Receiver<notify::Result<notify::Event>>,
    _watcher: Box<dyn PathWatcher>,
}

impl GalleryWatcher {
    pub(super) async fn run(self, event_tx: broadcast::Sender<GalleryEvent>) {
        let Self {
            mut notify_rx,
            _watcher,
        } = self;
        let mut last_reload = Instant::now() - Duration::from_secs(1);

        while let Some(res) = notify_rx.recv().await {
            process_watch_event(res, &event_tx, &mut last_reload);
        }
    }
}

pub(super) fn start_watcher(
    dir: &Path,
    create_watcher: WatcherFactory,
) -> Result<GalleryWatcher, WatchError> {
    let (notify_tx, notify_rx) =
        tokio::sync::mpsc::channel::<notify::Result<notify::Event>>(NOTIFY_CHANNEL_CAPACITY);
    let mut watcher = create_watcher(notify_tx).map_err(WatchError::Start)?;

    if dir.exists() {
        watcher
            .watch(dir, RecursiveMode::Recursive)
            .map_err(|source| WatchError::Register {
                path: dir.to_path_buf(),
                source,
            })?;
    }

    Ok(GalleryWatcher {
        notify_rx,
        _watcher: watcher,
    })
}

pub(super) fn make_watcher(
    notify_tx: tokio::sync::mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn PathWatcher>> {
    notify::recommended_watcher(move |res| {
        let _ = notify_tx.blocking_send(res);
    })
    .map(|watcher| Box::new(NotifyWatcher(watcher)) as Box<dyn PathWatcher>)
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
