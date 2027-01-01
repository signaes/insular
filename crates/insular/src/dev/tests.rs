use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use notify::EventKind;
use notify::event::{CreateKind, ModifyKind, RemoveKind};
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout};

use super::build::{BuildEvent, BuildFailure, build_site};
use super::decision::{ChangeKind, change_kind, should_rebuild};
use super::watch::{DEFAULT_DEBOUNCE, DevWatch, PathWatcher, handle_notify, watch_with};
use super::{DevError, DevOptions};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_site(name: &str) -> PathBuf {
    let n = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-watch-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("insular.json"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("pages")).unwrap();
    std::fs::write(dir.join("pages/index.html"), "<h1>Hi</h1>").unwrap();
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    std::fs::write(
        dir.join("layouts/base.html"),
        "<html><body><slot></slot></body></html>",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("components")).unwrap();
    std::fs::write(dir.join("components/note.html"), "<span>Note</span>").unwrap();
    std::fs::create_dir_all(dir.join("static")).unwrap();
    std::fs::write(dir.join("static/style.css"), "body { color: black; }").unwrap();
    std::fs::write(
        dir.join("DESIGN.md"),
        "---\ncolors:\n  primary: '#1A1C2E'\n---\n# Design\n",
    )
    .unwrap();
    dir
}

fn options() -> DevOptions {
    DevOptions {
        out: PathBuf::from("dist"),
        debounce: Duration::from_millis(50),
        home: None,
    }
}

fn modify_event(paths: Vec<PathBuf>) -> notify::Event {
    let mut event = notify::Event::new(EventKind::Modify(ModifyKind::Any));
    event.paths = paths;
    event
}

async fn next_event(watch: &mut DevWatch) -> BuildEvent {
    timeout(Duration::from_secs(5), watch.recv())
        .await
        .expect("timed out waiting for a build event")
        .expect("watch stream closed unexpectedly")
}

#[test]
fn dev_options_default_uses_dist_and_default_debounce() {
    let options = DevOptions::default();
    assert_eq!(options.out, PathBuf::from("dist"));
    assert_eq!(options.debounce, DEFAULT_DEBOUNCE);
    assert_eq!(options.home, None);
}

#[test]
fn change_decision_table_covers_kinds_paths_and_ignores() {
    let root = Path::new("/site");
    let out = Path::new("dist");
    let page = PathBuf::from("/site/pages/index.html");

    assert!(!should_rebuild(
        ChangeKind::Other,
        std::slice::from_ref(&page),
        root,
        out
    ));
    assert!(should_rebuild(ChangeKind::Modify, &[], root, out));
    assert!(should_rebuild(
        ChangeKind::Create,
        std::slice::from_ref(&page),
        root,
        out
    ));
    assert!(should_rebuild(
        ChangeKind::Remove,
        std::slice::from_ref(&page),
        root,
        out
    ));
    assert!(!should_rebuild(
        ChangeKind::Modify,
        &[PathBuf::from("/site/dist/assets.json")],
        root,
        out
    ));
    assert!(!should_rebuild(
        ChangeKind::Modify,
        &[PathBuf::from("/site/dist")],
        root,
        out
    ));

    let ignored = [
        "/site/pages/index.html.swp",
        "/site/pages/index.html.swx",
        "/site/pages/index.html.swo",
        "/site/pages/index.html~",
        "/site/pages/.#index.html",
        "/site/pages/#index.html#",
        "/site/.DS_Store",
    ];

    for path in ignored {
        assert!(
            !should_rebuild(ChangeKind::Modify, &[PathBuf::from(path)], root, out),
            "{path} should be ignored"
        );
    }

    assert!(should_rebuild(
        ChangeKind::Modify,
        &[PathBuf::from("/site/pages/index.html.swp"), page],
        root,
        out
    ));
    assert!(should_rebuild(
        ChangeKind::Modify,
        &[PathBuf::from("/")],
        root,
        out
    ));
}

#[test]
fn change_kind_maps_notify_event_kinds() {
    assert_eq!(
        change_kind(&EventKind::Create(CreateKind::Any)),
        ChangeKind::Create
    );
    assert_eq!(
        change_kind(&EventKind::Modify(ModifyKind::Any)),
        ChangeKind::Modify
    );
    assert_eq!(
        change_kind(&EventKind::Remove(RemoveKind::Any)),
        ChangeKind::Remove
    );
    assert_eq!(change_kind(&EventKind::Any), ChangeKind::Other);
}

#[test]
fn build_failure_formats_diagnostics_and_other_errors() {
    use crate::site::SiteError;
    use insular_core::{Diagnostic, TemplateError};

    let template = BuildFailure::from_error(SiteError::Template(TemplateError::new(
        Diagnostic::new("pages/index.html", 2, 3, "bad directive"),
    )));
    assert_eq!(template.diagnostics().len(), 1);
    assert_eq!(template.diagnostics()[0].message, "bad directive");
    assert!(template.to_string().contains("pages/index.html:2:3"));

    let diagnostics = BuildFailure::from_error(SiteError::Diagnostics(vec![
        Diagnostic::new("pages/a.html", 1, 1, "first"),
        Diagnostic::new("pages/b.html", 2, 2, "second"),
    ]));
    assert_eq!(diagnostics.diagnostics().len(), 2);
    assert_eq!(
        diagnostics.to_string(),
        "pages/a.html:1:1: first\npages/b.html:2:2: second"
    );

    let io = BuildFailure::from_error(SiteError::Io("disk".to_string()));
    assert!(io.diagnostics().is_empty());
    assert!(matches!(io.error(), SiteError::Io(_)));
    assert_eq!(io.to_string(), "I/O error: disk");
}

#[tokio::test]
async fn build_site_handles_relative_absolute_and_outside_out_dirs() {
    let dir = temp_site("build");
    let report = build_site(&dir, Path::new("dist"), None).unwrap();
    assert_eq!(report.pages, 1);
    assert!(dir.join("dist/index.html").is_file());

    let absolute_out = dir.join("dist");
    let report = build_site(&dir, &absolute_out, None).unwrap();
    assert_eq!(report.pages, 1);

    let home = dir.canonicalize().unwrap().join("home");
    let err = build_site(&dir, Path::new("home"), Some(&home)).unwrap_err();
    assert!(err.to_string().contains("home directory"), "{err}");

    let other = temp_site("other");
    let err = build_site(&dir, &other.join("dist"), None).unwrap_err();
    assert!(err.to_string().contains("outside the site root"));

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&other);
}

#[tokio::test]
async fn watch_rebuilds_after_page_component_style_and_design_changes() {
    let dir = temp_site("changes");
    let mut watch = super::watch(&dir, options()).await.unwrap();
    assert_eq!(watch.initial_report().pages, 1);
    assert!(!watch.is_finished());

    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("pages/index.html"), "<h1>Changed</h1>").unwrap();
    assert!(matches!(next_event(&mut watch).await, BuildEvent::Built(_)));
    let html = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
    assert!(html.contains("Changed"), "{html}");

    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("components/note.html"), "<span>Updated</span>").unwrap();
    assert!(matches!(next_event(&mut watch).await, BuildEvent::Built(_)));

    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("static/style.css"), "body { color: red; }").unwrap();
    assert!(matches!(next_event(&mut watch).await, BuildEvent::Built(_)));

    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(
        dir.join("DESIGN.md"),
        "---\ncolors:\n  primary: '#334455'\n---\n# Design\n",
    )
    .unwrap();
    assert!(matches!(next_event(&mut watch).await, BuildEvent::Built(_)));

    watch.shutdown().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn watch_reports_failure_then_recovery() {
    let dir = temp_site("recover");
    let mut watch = super::watch(&dir, options()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;

    std::fs::write(dir.join("pages/index.html"), "<div :else></div>").unwrap();
    let event = next_event(&mut watch).await;

    let BuildEvent::Failed(failure) = event else {
        panic!("expected a failed build");
    };
    assert!(!failure.diagnostics().is_empty());
    assert!(!failure.to_string().is_empty());

    tokio::time::sleep(Duration::from_millis(300)).await;
    std::fs::write(dir.join("pages/index.html"), "<h1>Fixed</h1>").unwrap();
    assert!(matches!(next_event(&mut watch).await, BuildEvent::Built(_)));
    let html = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
    assert!(html.contains("Fixed"), "{html}");

    watch.shutdown().await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn watch_shutdown_stops_the_task_and_drop_aborts_it() {
    let dir = temp_site("shutdown");
    let mut watch = super::watch(&dir, options()).await.unwrap();
    assert!(!watch.is_finished());
    watch.shutdown().await;
    assert!(watch.is_finished());
    assert!(watch.recv().await.is_none());
    watch.shutdown().await;

    std::fs::write(dir.join("pages/index.html"), "<h1>After</h1>").unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let html = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
    assert!(html.contains("Hi"), "{html}");

    let drop_dir = temp_site("drop");
    let dropped = super::watch(&drop_dir, options()).await.unwrap();
    assert!(!dropped.is_finished());
    drop(dropped);
    std::fs::write(drop_dir.join("pages/index.html"), "<h1>Dropped</h1>").unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let html = std::fs::read_to_string(drop_dir.join("dist/index.html")).unwrap();
    assert!(html.contains("Hi"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&drop_dir);
}

fn fail_watcher(
    _tx: mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn PathWatcher>> {
    Err(notify::Error::generic("boom"))
}

struct AcceptingWatcher;

impl PathWatcher for AcceptingWatcher {
    fn watch(&mut self, _path: &Path, _mode: notify::RecursiveMode) -> notify::Result<()> {
        Ok(())
    }
}

fn closed_channel_watcher(
    _tx: mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn PathWatcher>> {
    Ok(Box::new(AcceptingWatcher))
}

struct FailingWatchWatcher;

impl PathWatcher for FailingWatchWatcher {
    fn watch(&mut self, _path: &Path, _mode: notify::RecursiveMode) -> notify::Result<()> {
        Err(notify::Error::generic("watch boom"))
    }
}

fn failing_watch_watcher(
    _tx: mpsc::Sender<notify::Result<notify::Event>>,
) -> notify::Result<Box<dyn PathWatcher>> {
    Ok(Box::new(FailingWatchWatcher))
}

#[tokio::test]
async fn watch_reports_initial_build_and_watcher_errors() {
    let dir = temp_site("errors");
    let broken = temp_site("broken");
    std::fs::write(broken.join("insular.json"), "not json").unwrap();

    let err = match super::watch(&broken, options()).await {
        Err(err) => err,
        Ok(_) => panic!("expected an initial build error"),
    };
    assert!(matches!(err, DevError::Build(_)));
    assert!(!err.to_string().is_empty());

    let result = watch_with(&dir, options(), fail_watcher).await;
    let err: DevError = match result {
        Err(err) => err,
        Ok(_) => panic!("expected a watcher error"),
    };
    assert_eq!(err.to_string(), "cannot start file watcher: boom");

    let result = watch_with(&dir, options(), failing_watch_watcher).await;
    let err: DevError = match result {
        Err(err) => err,
        Ok(_) => panic!("expected a watch registration error"),
    };
    let watched = dir.join("pages");
    assert_eq!(
        err.to_string(),
        format!(
            "cannot start file watcher: failed to watch {}: watch boom",
            watched.display()
        )
    );

    let mut closed = watch_with(&dir, options(), closed_channel_watcher)
        .await
        .unwrap();
    assert!(closed.recv().await.is_none());
    tokio::task::yield_now().await;
    assert!(closed.is_finished());
    closed.shutdown().await;

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&broken);
}

#[tokio::test]
async fn handle_notify_covers_errors_ignores_debounce_and_outcomes() {
    let dir = temp_site("notify");
    let root = dir.clone();
    let out = PathBuf::from("dist");
    let (tx, mut rx) = mpsc::channel(8);
    let mut last_build = None;

    handle_notify(
        Err(notify::Error::generic("bad")),
        &root,
        &out,
        None,
        Duration::from_millis(50),
        &mut last_build,
        &tx,
    )
    .await;
    assert!(rx.try_recv().is_err());

    handle_notify(
        Ok(modify_event(vec![dir.join("pages/index.html")])),
        &root,
        &out,
        None,
        Duration::from_millis(50),
        &mut last_build,
        &tx,
    )
    .await;
    assert!(matches!(rx.recv().await.unwrap(), BuildEvent::Built(_)));

    let mut throttled = Some(Instant::now());
    handle_notify(
        Ok(modify_event(vec![dir.join("pages/index.html")])),
        &root,
        &out,
        None,
        Duration::from_millis(50),
        &mut throttled,
        &tx,
    )
    .await;
    assert!(rx.try_recv().is_err());

    let mut fresh = None;
    handle_notify(
        Ok(modify_event(vec![dir.join("dist/assets.json")])),
        &root,
        &out,
        None,
        Duration::from_millis(50),
        &mut fresh,
        &tx,
    )
    .await;
    assert!(rx.try_recv().is_err());

    let mut old = Some(Instant::now() - Duration::from_secs(1));
    handle_notify(
        Ok(modify_event(vec![dir.join("pages/index.html")])),
        &root,
        &out,
        None,
        Duration::from_millis(50),
        &mut old,
        &tx,
    )
    .await;
    assert!(matches!(rx.recv().await.unwrap(), BuildEvent::Built(_)));

    std::fs::write(dir.join("pages/index.html"), "<div :else></div>").unwrap();
    let mut fresh = None;
    handle_notify(
        Ok(modify_event(vec![dir.join("pages/index.html")])),
        &root,
        &out,
        None,
        Duration::from_millis(50),
        &mut fresh,
        &tx,
    )
    .await;
    assert!(matches!(rx.recv().await.unwrap(), BuildEvent::Failed(_)));

    let _ = std::fs::remove_dir_all(&dir);
}
