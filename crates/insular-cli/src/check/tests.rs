#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::tree::collect_component_diagnostics;
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-check-tests-{n}"));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn write_file(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

#[test]
fn check_prefers_flat_component_over_directory() {
    let dir = temp_dir();
    // Flat component is valid; directory component with malformed syntax
    // should be ignored because flat wins.
    write_file(&dir.join("button.html"), "<button>Flat</button>");
    write_file(&dir.join("button/button.html"), "<button>");

    let entries = insular::site::components::discover(&dir);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].html_path, dir.join("button.html"));

    let diagnostics = collect_component_diagnostics(&dir, &entries);
    assert!(diagnostics.is_empty());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn check_reports_directory_component_error_path() {
    let dir = temp_dir();
    write_file(
        &dir.join("card/card.html"),
        r#"<article :bad="true"></article>"#,
    );

    let entries = insular::site::components::discover(&dir);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].html_path, dir.join("card/card.html"));

    let diagnostics = collect_component_diagnostics(&dir, &entries);
    assert!(!diagnostics.is_empty());
    assert!(
        diagnostics.iter().any(|d| d.path == *"card/card.html"),
        "expected at least one diagnostic pointing to card/card.html"
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn check_succeeds_for_valid_directory_component() {
    let dir = temp_dir();
    write_file(&dir.join("card/card.html"), "<article>Card</article>");

    let entries = insular::site::components::discover(&dir);
    let diagnostics = collect_component_diagnostics(&dir, &entries);
    assert!(diagnostics.is_empty());

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn check_accepts_svg_component_and_reports_svg_root_error() {
    let dir = temp_dir();
    write_file(
        &dir.join("icon.svg"),
        r#"<svg viewBox="0 0 1 1"><path d="M0 0"/></svg>"#,
    );

    let entries = insular::site::components::discover(&dir);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].html_path, dir.join("icon.svg"));
    assert!(collect_component_diagnostics(&dir, &entries).is_empty());

    write_file(&dir.join("bad.svg"), "<div></div>");
    let entries = insular::site::components::discover(&dir);
    let diagnostics = collect_component_diagnostics(&dir, &entries);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.path == *"bad.svg" && d.message.contains("bad")),
        "{diagnostics:?}"
    );

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn check_component_tree_validates_sidecars_and_template_props() {
    let dir = temp_dir();
    write_file(&dir.join("card.html"), "<article>{{ label }}</article>");
    write_file(
        &dir.join("card.types.ts"),
        "export type Props = { label: string };\n",
    );
    write_file(
        &dir.join("parent.html"),
        r#"<link rel="insular-import" href="./card.html"><card extra="x"></card>"#,
    );
    let entries = insular::site::components::discover(&dir);
    let diagnostics = collect_component_diagnostics(&dir, &entries);
    assert!(
        diagnostics.iter().any(
            |d| d.path == *"parent.html" && d.message.contains("missing required prop `label`")
        ),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.path == *"parent.html" && d.message.contains("unknown prop `extra`")),
        "{diagnostics:?}"
    );

    write_file(&dir.join("card.types.ts"), "export type Props = string;\n");
    let diagnostics = collect_component_diagnostics(&dir, &entries);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.path == *"card.types.ts"
                && d.message.contains("must be an object type literal")),
        "{diagnostics:?}"
    );
    fs::remove_dir_all(&dir).ok();
}
