use super::*;

#[test]
fn run_creates_missing_html_snapshot_without_update() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":false}"#,
    );

    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());
    let html_created = result
        .created
        .iter()
        .any(|c| c.component == "button" && c.fixture == "default" && c.kind == "html");
    assert!(html_created, "expected HTML snapshot to be created");
    assert!(
        !dir.join("tests/button/default.snapshot.js").exists(),
        "JS snapshot should not be created when js is false"
    );
    assert_eq!(
        fs::read_to_string(dir.join("tests/button/default.snapshot.html")).unwrap(),
        "<button>Hi</button>"
    );
}

#[test]
fn run_creates_missing_js_snapshot_without_update() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":true}"#,
    );

    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());
    let js_created = result
        .created
        .iter()
        .any(|c| c.component == "button" && c.fixture == "default" && c.kind == "js");
    assert!(js_created, "expected JS snapshot to be created");
    assert!(dir.join("tests/button/default.snapshot.js").is_file());
}

#[test]
fn run_update_overwrites_existing_mismatch() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"}}"#,
    );
    write_file(
        &dir.join("tests/button/default.snapshot.html"),
        "<button>Bye</button>",
    );

    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty());
    let html_updated = result
        .created
        .iter()
        .any(|c| c.component == "button" && c.fixture == "default" && c.kind == "html");
    assert!(html_updated, "expected HTML snapshot to be updated");
    assert_eq!(
        fs::read_to_string(dir.join("tests/button/default.snapshot.html")).unwrap(),
        "<button>Hi</button>"
    );
}

#[test]
fn run_with_options_verify_fails_on_missing_snapshot() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":false}"#,
    );

    let result = run_with_options(
        &dir,
        &RunOptions {
            update: false,
            verify: true,
        },
    )
    .unwrap();
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].outcome, SnapshotOutcome::Missing);
    assert!(
        result.created.is_empty(),
        "verify mode must not create snapshots"
    );
    assert!(
        !dir.join("tests/button/default.snapshot.html").exists(),
        "verify mode must not write snapshots"
    );
}

#[test]
fn run_with_options_verify_succeeds_when_snapshots_exist() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":false}"#,
    );
    write_file(
        &dir.join("tests/button/default.snapshot.html"),
        "<button>Hi</button>",
    );

    let result = run_with_options(
        &dir,
        &RunOptions {
            update: false,
            verify: true,
        },
    )
    .unwrap();
    assert!(result.failures.is_empty());
    assert!(result.created.is_empty());
}
