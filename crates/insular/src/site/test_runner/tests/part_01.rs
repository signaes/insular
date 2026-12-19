use super::*;

#[test]
fn run_matches_html_snapshot_for_flat_component() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"}}"#,
    );
    write_file(
        &dir.join("tests/button/default.snapshot.html"),
        "<button>Hi</button>",
    );

    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());
}

#[test]
fn run_reports_html_mismatch() {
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

    let result = run(&dir, false).unwrap();
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].component, "button");
    assert_eq!(result.failures[0].fixture, "default");
    assert_eq!(result.failures[0].kind, "html");
    assert!(
        matches!(result.failures[0].outcome, SnapshotOutcome::Mismatch { .. }),
        "expected mismatch, got {:?}",
        result.failures[0].outcome
    );
}

#[test]
fn run_updates_missing_snapshots() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"}}"#,
    );

    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty());
    assert!(!result.created.is_empty());
    assert_eq!(
        fs::read_to_string(dir.join("tests/button/default.snapshot.html")).unwrap(),
        "<button>Hi</button>"
    );
    assert!(dir.join("tests/button/default.snapshot.js").is_file());
}

#[test]
fn run_matches_directory_component() {
    let dir = temp_dir();
    write_file(
        &dir.join("card/card.html"),
        "<article>{{ title }}</article>",
    );
    write_file(
        &dir.join("card/tests/default.test.json"),
        r#"{"props":{"title":"Hello"}}"#,
    );
    write_file(
        &dir.join("card/tests/default.snapshot.html"),
        "<article>Hello</article>",
    );

    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());
}

#[test]
fn run_renders_slot_content() {
    let dir = temp_dir();
    write_file(&dir.join("card.html"), "<article><slot></slot></article>");
    write_file(
        &dir.join("tests/card/default.test.json"),
        r#"{"slots":{"default":"<span>icon</span>"}}"#,
    );
    write_file(
        &dir.join("tests/card/default.snapshot.html"),
        "<article><span>icon</span></article>",
    );

    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());
}

#[test]
fn run_generates_salt_bundle_snapshot_when_salt_is_used() {
    let dir = temp_dir();
    write_file(
        &dir.join("dropdown.html"),
        r#"<div><button @click.prevent-default="toggle('.menu', 'open')">Open</button><div class="menu">Items</div></div>"#,
    );
    write_file(
        &dir.join("tests/dropdown/default.test.json"),
        r#"{"js":false}"#,
    );
    write_file(
        &dir.join("tests/dropdown/default.snapshot.html"),
        r#"<div><button data-insular-salt-click='{"m":["prevent-default"],"f":[],"a":["toggle",".menu","open"]}'>Open</button><div class="menu">Items</div></div>"#,
    );

    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty());

    let salt_snapshot =
        fs::read_to_string(dir.join("tests/dropdown/default.snapshot.salt.js")).unwrap();
    assert!(salt_snapshot.contains("function toggle("));
    assert!(salt_snapshot.contains("function preventDefault("));
    assert!(salt_snapshot.contains("\"toggle\": toggle"));
    assert!(salt_snapshot.contains("mount(document, saltRegistry)"));
}

#[test]
fn run_reports_salt_bundle_mismatch() {
    let dir = temp_dir();
    write_file(
        &dir.join("dropdown.html"),
        r#"<div><button @click="toggle('.menu', 'open')">Open</button></div>"#,
    );
    write_file(
        &dir.join("tests/dropdown/default.test.json"),
        r#"{"js":false}"#,
    );
    write_file(
        &dir.join("tests/dropdown/default.snapshot.html"),
        r#"<div><button data-insular-salt-click="{&quot;a&quot;:[&quot;toggle&quot;,&quot;.menu&quot;,&quot;open&quot;],&quot;f&quot;:[],&quot;m&quot;:[]}">Open</button></div>"#,
    );
    write_file(
        &dir.join("tests/dropdown/default.snapshot.salt.js"),
        "// stale bundle\n",
    );

    let result = run(&dir, false).unwrap();
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].component, "dropdown");
    assert_eq!(result.failures[0].fixture, "default");
    assert_eq!(result.failures[0].kind, "salt");
    assert!(
        matches!(result.failures[0].outcome, SnapshotOutcome::Mismatch { .. }),
        "expected mismatch, got {:?}",
        result.failures[0].outcome
    );
}
