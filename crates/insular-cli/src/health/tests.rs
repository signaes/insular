#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::checks::check_health;
use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-health-{n}"));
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
fn health_reports_ok_for_minimal_site() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(&dir.join("layouts/base.html"), "<main><slot></slot></main>");

    let result = check_health(&dir, None).unwrap();
    assert!(result.ok);
    assert!(
        result
            .checks
            .iter()
            .any(|c| c.name == "project structure" && c.status == CheckStatus::Ok)
    );
    assert!(
        result
            .checks
            .iter()
            .any(|c| c.name == "build readiness" && c.status == CheckStatus::Ok)
    );
}

#[test]
fn health_reports_error_for_broken_config() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "not json");

    let result = check_health(&dir, None).unwrap();
    assert!(!result.ok);
    assert!(
        result
            .checks
            .iter()
            .any(|c| c.name == "project structure" && c.status == CheckStatus::Error)
    );
}

#[test]
fn health_reports_error_for_unparseable_component() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(&dir.join("components/bad/bad.html"), "<button :else>");

    let result = check_health(&dir, None).unwrap();
    assert!(!result.ok);
    let parse_check = result
        .checks
        .iter()
        .find(|c| c.name == "component parse")
        .unwrap();
    assert_eq!(parse_check.status, CheckStatus::Error);
    assert!(parse_check.details.iter().any(|d| d.contains(":else")));
}

#[test]
fn health_reports_warning_for_pending_snapshots() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(
        &dir.join("components/button/button.html"),
        "<button>Hi</button>",
    );
    write_file(
        &dir.join("components/button/tests/default.test.json"),
        r#"{"props":{},"js":false}"#,
    );

    let result = check_health(&dir, None).unwrap();
    let snapshot_check = result
        .checks
        .iter()
        .find(|c| c.name == "snapshot status")
        .unwrap();
    assert_eq!(snapshot_check.status, CheckStatus::Warning);
    assert!(
        snapshot_check
            .details
            .iter()
            .any(|d| d.contains("button/default"))
    );
}

#[test]
fn health_reports_error_for_broken_lock() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(&dir.join("components/insular.lock.json"), "not json");

    let result = check_health(&dir, None).unwrap();
    assert!(!result.ok);
    let lock_check = result
        .checks
        .iter()
        .find(|c| c.name == "lock consistency")
        .unwrap();
    assert_eq!(lock_check.status, CheckStatus::Error);
}

#[test]
fn health_reports_installed_lock_entries() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(
        &dir.join("components/button/button.html"),
        "<button>Hi</button>",
    );
    write_file(
        &dir.join("components/insular.lock.json"),
        r#"{
            "version": 1,
            "components": {
                "button@1.0.0": {
                    "name": "button",
                    "version": "1.0.0",
                    "source": "https://example.com/button",
                    "hash": "sha256:abc",
                    "dependents": []
                }
            },
            "graph": {}
        }"#,
    );

    let result = check_health(&dir, None).unwrap();
    let lock_check = result
        .checks
        .iter()
        .find(|c| c.name == "lock consistency")
        .unwrap();
    assert_eq!(lock_check.status, CheckStatus::Ok);
    assert!(lock_check.details[0].contains("button@1.0.0"));
}

#[test]
fn health_reports_pending_js_and_salt_and_bad_fixtures() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(
        &dir.join("components/button/button.html"),
        "<button data-insular-salt-click='{\"a\":[\"toggle\"]}'>Hi</button>",
    );
    write_file(
        &dir.join("components/button/tests/default.test.json"),
        r#"{"props":{},"js":true}"#,
    );
    let result = check_health(&dir, None).unwrap();
    let snapshot_check = result
        .checks
        .iter()
        .find(|c| c.name == "snapshot status")
        .unwrap();
    assert!(snapshot_check.details.iter().any(|d| d.contains("(js)")));
    assert!(snapshot_check.details.iter().any(|d| d.contains("(salt)")));

    let bad = temp_dir();
    write_file(&bad.join("insular.json"), "{}");
    write_file(&bad.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(
        &bad.join("components/button/button.html"),
        "<button>Hi</button>",
    );
    write_file(
        &bad.join("components/button/tests/default.test.json"),
        "{not json",
    );
    let result = check_health(&bad, None).unwrap();
    assert!(result.checks.iter().any(|c| c.name == "snapshot status"));
}

#[test]
fn health_reports_unparseable_component_with_fixture() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(&dir.join("components/bad/bad.html"), "<button :else>");
    write_file(
        &dir.join("components/bad/tests/default.test.json"),
        r#"{"props":{}}"#,
    );
    let result = check_health(&dir, None).unwrap();
    assert!(!result.ok);
}

#[test]
fn health_reports_site_load_and_build_failures() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    write_file(&dir.join("pages/bad.html"), "<div :else></div>");

    let result = check_health(&dir, None).unwrap();
    assert!(!result.ok);
    let build = result
        .checks
        .iter()
        .find(|c| c.name == "build readiness")
        .unwrap();
    assert_eq!(build.status, CheckStatus::Error);

    let load_fail = temp_dir();
    write_file(&load_fail.join("insular.json"), "{}");
    write_file(&load_fail.join("pages/orphan.json"), "{}");
    let result = check_health(&load_fail, None).unwrap();
    let build = result
        .checks
        .iter()
        .find(|c| c.name == "build readiness")
        .unwrap();
    assert_eq!(build.status, CheckStatus::Error);
    assert!(build.message.contains("cannot load site"));
}

#[test]
fn health_passes_injected_home_to_build_validation() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), r#"{"out":"home"}"#);
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    let root = dir.canonicalize().unwrap();
    let home = root.join("home");

    let result = check_health(&dir, Some(&home)).unwrap();
    assert!(!result.ok);
    let build = result
        .checks
        .iter()
        .find(|c| c.name == "build readiness")
        .unwrap();
    assert_eq!(build.status, CheckStatus::Error);
    assert!(
        build.message.contains("home directory"),
        "{}",
        build.message
    );

    let result = check_health(&dir, None).unwrap();
    assert!(result.ok);
}

#[test]
fn format_health_covers_statuses_and_details() {
    use super::report::format_health;

    let result = HealthResult {
        ok: false,
        root: "/root".to_string(),
        checks: vec![
            HealthCheck {
                name: "ok-check",
                status: CheckStatus::Ok,
                message: "fine".to_string(),
                details: Vec::new(),
            },
            HealthCheck {
                name: "warn-check",
                status: CheckStatus::Warning,
                message: "careful".to_string(),
                details: vec!["detail".to_string()],
            },
            HealthCheck {
                name: "err-check",
                status: CheckStatus::Error,
                message: "broken".to_string(),
                details: Vec::new(),
            },
        ],
    };
    let text = format_health(&result);
    assert!(text.contains("ok ok-check: fine"));
    assert!(text.contains("warning warn-check: careful"));
    assert!(text.contains("  - detail"));
    assert!(text.contains("error err-check: broken"));
}

#[test]
fn run_reports_success_and_failure() {
    let dir = temp_dir();
    write_file(&dir.join("insular.json"), "{}");
    write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
    assert_eq!(run(&dir, Output::Text), ExitCode::SUCCESS);
    assert_eq!(run(&dir, Output::Json), ExitCode::SUCCESS);

    write_file(&dir.join("components/bad/bad.html"), "<button :else>");
    assert_eq!(run(&dir, Output::Text), ExitCode::FAILURE);

    let missing = dir.join("missing");
    assert_eq!(run(&missing, Output::Text), ExitCode::FAILURE);
}
