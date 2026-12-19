#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::gather::gather_status;
use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-status-{n}"));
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
fn status_reports_components_and_pending_snapshots() {
    let dir = temp_dir();
    let components_dir = dir.join("components");
    write_file(
        &components_dir.join("button/button.html"),
        "<button>Hi</button>",
    );
    write_file(
        &components_dir.join("button/button.css"),
        "button { color: red; }",
    );
    write_file(
        &components_dir.join("button/tests/default.test.json"),
        r#"{"props":{},"js":false}"#,
    );

    let status = gather_status(&dir).unwrap();
    assert_eq!(status.components.len(), 1);
    assert_eq!(status.components[0].name, "button");
    assert_eq!(status.components[0].shape, "directory");
    assert!(status.components[0].has_css);
    assert!(!status.components[0].has_js);
    assert_eq!(status.pending_snapshots.len(), 1);
    assert_eq!(status.pending_snapshots[0].kind, "html");
}

#[test]
fn status_reports_aliases_themes_and_lock() {
    let dir = temp_dir();
    write_file(
        &dir.join("insular.json"),
        r#"{
                "aliases": {"shadcn-button": "components/shadcn/button"},
                "theme": ["themes/acme.css"]
            }"#,
    );
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    write_file(&dir.join("themes/acme.css"), ":root{--a:1}");

    let components_dir = dir.join("components");
    std::fs::create_dir_all(&components_dir).unwrap();
    write_file(
        &components_dir.join("insular.lock.json"),
        r#"{
                "version": 1,
                "components": {
                    "button@1.0.0": {
                        "name": "button",
                        "version": "1.0.0",
                        "source": "https://example.com/components/button",
                        "hash": "sha256:abc",
                        "dependents": []
                    }
                },
                "graph": {}
            }"#,
    );

    let status = gather_status(&dir).unwrap();
    assert_eq!(status.aliases.len(), 1);
    assert_eq!(status.aliases[0].alias, "shadcn-button");
    assert_eq!(status.themes.len(), 1);
    assert_eq!(status.themes[0], "themes/acme.css");
    assert_eq!(status.lock.len(), 1);
    assert_eq!(status.lock[0].name, "button");
}

#[test]
fn status_handles_missing_components_directory() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");

    let status = gather_status(&dir).unwrap();
    assert!(status.components.is_empty());
    assert!(status.lock.is_empty());
    assert!(status.pending_snapshots.is_empty());

    let missing = temp_dir().join("does-not-exist");
    let err = gather_status(&missing).err().unwrap();
    assert!(err.to_string().contains("cannot resolve"));
}

#[test]
fn status_reports_pending_js_and_salt_snapshots() {
    let dir = temp_dir();
    let components_dir = dir.join("components");
    write_file(
        &components_dir.join("button/button.html"),
        "<button data-insular-salt-click='{\"a\":[\"toggle\"]}'>Hi</button>",
    );
    write_file(
        &components_dir.join("button/tests/default.test.json"),
        r#"{"props":{},"js":true}"#,
    );

    let status = gather_status(&dir).unwrap();
    let kinds: Vec<&str> = status.pending_snapshots.iter().map(|p| p.kind).collect();
    assert!(kinds.contains(&"html"));
    assert!(kinds.contains(&"js"));
    assert!(kinds.contains(&"salt"));

    write_file(
        &components_dir.join("button/tests/default.snapshot.html"),
        "x",
    );
    write_file(
        &components_dir.join("button/tests/default.snapshot.js"),
        "x",
    );
    write_file(
        &components_dir.join("button/tests/default.snapshot.salt.js"),
        "x",
    );
    let status = gather_status(&dir).unwrap();
    assert!(status.pending_snapshots.is_empty());
}

#[test]
fn status_reports_invalid_fixture_and_component_parse_errors() {
    let dir = temp_dir();
    let components_dir = dir.join("components");
    write_file(
        &components_dir.join("button/button.html"),
        "<button>Hi</button>",
    );
    write_file(
        &components_dir.join("button/tests/default.test.json"),
        "{not json",
    );
    let err = gather_status(&dir).err().unwrap();
    assert!(err.to_string().contains("fixture") || err.to_string().contains("JSON"));

    let dir2 = temp_dir();
    let components2 = dir2.join("components");
    write_file(&components2.join("button/button.html"), "<button :else>");
    write_file(
        &components2.join("button/tests/default.test.json"),
        r#"{"props":{}}"#,
    );
    let err = gather_status(&dir2).err().unwrap();
    assert!(err.to_string().contains("cannot parse"));
}

#[test]
fn status_reports_flat_component_with_js() {
    let dir = temp_dir();
    let components_dir = dir.join("components");
    write_file(&components_dir.join("button.html"), "<button>Hi</button>");
    write_file(&components_dir.join("button.js"), "export default {};");

    let status = gather_status(&dir).unwrap();
    assert_eq!(status.components.len(), 1);
    assert_eq!(status.components[0].shape, "flat");
    assert!(status.components[0].has_js);
}

#[test]
fn format_status_covers_empty_and_populated_sections() {
    use super::report::format_status;

    let empty = StatusResult {
        ok: true,
        root: "/root".to_string(),
        components: Vec::new(),
        aliases: Vec::new(),
        themes: Vec::new(),
        lock: Vec::new(),
        pending_snapshots: Vec::new(),
    };
    let text = format_status(&empty);
    assert!(text.contains("components (0):\n  none"));
    assert!(text.contains("aliases (0):\n  none"));
    assert!(text.contains("themes (0):\n  none"));
    assert!(text.contains("lock entries (0):\n  none"));
    assert!(text.contains("pending snapshots (0):\n  none"));

    let populated = StatusResult {
        ok: true,
        root: "/root".to_string(),
        components: vec![ComponentStatus {
            name: "button".to_string(),
            path: "button/button.html".to_string(),
            shape: "directory",
            has_css: true,
            has_js: true,
        }],
        aliases: vec![AliasStatus {
            alias: "ui-button".to_string(),
            path: "components/button".to_string(),
        }],
        themes: vec!["themes/acme.css".to_string()],
        lock: vec![LockStatus {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "https://example.com/button".to_string(),
            hash: "sha256:abc".to_string(),
            dependents: vec![],
        }],
        pending_snapshots: vec![PendingSnapshot {
            component: "button".to_string(),
            fixture: "default".to_string(),
            kind: "html",
            path: "button/tests/default.snapshot.html".to_string(),
        }],
    };
    let text = format_status(&populated);
    assert!(text.contains("button (directory, css, js) at button/button.html"));
    assert!(text.contains("ui-button -> components/button"));
    assert!(text.contains("  themes/acme.css"));
    assert!(text.contains("button@1.0.0 from https://example.com/button (hash: sha256:abc)"));
    assert!(text.contains("button / default (html) at button/tests/default.snapshot.html"));
}

#[test]
fn status_reports_config_and_lock_errors() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "not json");
    let err = gather_status(&dir).err().unwrap();
    assert!(!err.to_string().is_empty());

    let lock_dir = temp_dir();
    write_file(&lock_dir.join("insular.json"), "{}");
    write_file(&lock_dir.join("components/insular.lock.json"), "not json");
    let err = gather_status(&lock_dir).err().unwrap();
    assert!(!err.to_string().is_empty());
}

#[test]
fn run_reports_success_and_failure() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    assert_eq!(run(&dir, Output::Text), ExitCode::SUCCESS);
    assert_eq!(run(&dir, Output::Json), ExitCode::SUCCESS);

    let missing = dir.join("missing");
    assert_eq!(run(&missing, Output::Text), ExitCode::FAILURE);
}
