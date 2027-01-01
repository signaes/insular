//! Filesystem watcher loop, debounce, and shutdown handle.

use std::path::{Path, PathBuf};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::site::BuildReport;

use super::build::{BuildEvent, build_site};
use super::decision::{change_kind, should_rebuild};
use super::{DevError, DevOptions};

/// Paths under the site root that trigger rebuilds.
const WATCHED_PATHS: [&str; 8] = [
    "pages",
    "layouts",
    "content",
    "data",
    "components",
    "static",
    "insular.json",
    "DESIGN.md",
];

/// Default minimum interval between rebuilds.
pub(super) const DEFAULT_DEBOUNCE: Duration = Duration::from_millis(200);

const NOTIFY_CHANNEL_CAPACITY: usize = 32;
const EVENT_CHANNEL_CAPACITY: usize = 16;

pub(super) trait PathWatcher: Send {
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()>;
}

type WatcherFactory =
    fn(mpsc::Sender<notify::Result<notify::Event>>) -> notify::Result<Box<dyn PathWatcher>>;

struct NotifyWatcher(RecommendedWatcher);

impl PathWatcher for NotifyWatcher {
    fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()> {
        self.0.watch(path, mode)
    }
}

/// Handle to a running build-and-watch loop.
///
/// The initial build has already run when [`watch`] returns it. Subsequent
/// rebuild outcomes arrive from [`DevWatch::recv`]. Dropping the handle stops
/// the watcher task; [`DevWatch::shutdown`] waits for it to finish.
pub struct DevWatch {
    initial: BuildReport,
    events: mpsc::Receiver<BuildEvent>,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
}

impl DevWatch {
    /// Report of the initial build performed before watching started.
    pub fn initial_report(&self) -> &BuildReport {
        &self.initial
    }

    /// Wait for the next rebuild outcome.
    pub async fn recv(&mut self) -> Option<BuildEvent> {
        self.events.recv().await
    }

    /// Whether the watcher task has stopped.
    pub fn is_finished(&self) -> bool {
        self.task.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stop the watcher and wait for its task to finish.
    pub async fn shutdown(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }

        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

impl Drop for DevWatch {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }

        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

/// Build the site once, start watching it, and return the watch handle.
///
/// The initial build runs before the watcher starts; a failed initial build
/// returns [`DevError::Build`] without starting a watcher. A watcher that cannot
/// be created, or a watched path that cannot be registered, returns
/// [`DevError::Watcher`] naming the failure instead of continuing without live
/// reload. Later changes to a page, layout, component, style, data, content,
/// `insular.json`, or `DESIGN.md` rebuild the site and yield [`BuildEvent`]
/// outcomes. Changes under the output directory and editor swap files are
/// ignored.
pub async fn watch(root: &Path, options: DevOptions) -> Result<DevWatch, DevError> {
    watch_with(root, options, make_watcher).await
}

pub(super) async fn watch_with(
    root: &Path,
    options: DevOptions,
    create_watcher: WatcherFactory,
) -> Result<DevWatch, DevError> {
    let initial =
        build_site(root, &options.out, options.home.as_deref()).map_err(DevError::Build)?;
    let (notify_tx, notify_rx) = mpsc::channel(NOTIFY_CHANNEL_CAPACITY);
    let mut watcher = create_watcher(notify_tx).map_err(watcher_error)?;
    watch_paths(watcher.as_mut(), root)?;
    let (events_tx, events_rx) = mpsc::channel(EVENT_CHANNEL_CAPACITY);
    let (shutdown_tx, shutdown_rx) = oneshot::channel();
    let state = LoopState {
        root: root.to_path_buf(),
        out: options.out,
        home: options.home,
        debounce: options.debounce,
        _watcher: watcher,
        notify_rx,
        events: events_tx,
    };
    let task = tokio::spawn(run_loop(state, shutdown_rx));

    Ok(DevWatch {
        initial,
        events: events_rx,
        shutdown: Some(shutdown_tx),
        task: Some(task),
    })
}

fn watcher_error(err: notify::Error) -> DevError {
    DevError::Watcher(err.to_string())
}

fn make_watcher(
    notify_tx: mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn PathWatcher>> {
    notify::recommended_watcher(move |res| {
        let _ = notify_tx.blocking_send(res);
    })
    .map(|watcher| Box::new(NotifyWatcher(watcher)) as Box<dyn PathWatcher>)
}

fn watch_paths(watcher: &mut dyn PathWatcher, root: &Path) -> Result<(), DevError> {
    for name in WATCHED_PATHS {
        let path = root.join(name);

        if !path.exists() {
            continue;
        }

        let mode = if path.is_dir() {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        watcher
            .watch(&path, mode)
            .map_err(|err| watch_path_error(&path, err))?;
    }
    Ok(())
}

fn watch_path_error(path: &Path, err: notify::Error) -> DevError {
    DevError::Watcher(format!("failed to watch {}: {err}", path.display()))
}

struct LoopState {
    root: PathBuf,
    out: PathBuf,
    home: Option<PathBuf>,
    debounce: Duration,
    _watcher: Box<dyn PathWatcher>,
    notify_rx: mpsc::Receiver<notify::Result<notify::Event>>,
    events: mpsc::Sender<BuildEvent>,
}

async fn run_loop(state: LoopState, mut shutdown: oneshot::Receiver<()>) {
    let LoopState {
        root,
        out,
        home,
        debounce,
        _watcher,
        mut notify_rx,
        events,
    } = state;
    let mut last_build = None;

    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            res = notify_rx.recv() => {
                let Some(res) = res else { break };
                handle_notify(
                    res,
                    &root,
                    &out,
                    home.as_deref(),
                    debounce,
                    &mut last_build,
                    &events,
                )
                .await;
            }
        }
    }
}

pub(super) async fn handle_notify(
    res: notify::Result<notify::Event>,
    root: &Path,
    out: &Path,
    home: Option<&Path>,
    debounce: Duration,
    last_build: &mut Option<Instant>,
    events: &mpsc::Sender<BuildEvent>,
) {
    let Ok(event) = res else {
        return;
    };

    if !should_rebuild(change_kind(&event.kind), &event.paths, root, out) {
        return;
    }

    if !debounce_elapsed(*last_build, debounce) {
        return;
    }

    *last_build = Some(Instant::now());
    let event = match build_site(root, out, home) {
        Ok(report) => BuildEvent::Built(report),
        Err(failure) => BuildEvent::Failed(failure),
    };
    let _ = events.send(event).await;
}

fn debounce_elapsed(last_build: Option<Instant>, debounce: Duration) -> bool {
    last_build.is_none_or(|instant| instant.elapsed() >= debounce)
}
