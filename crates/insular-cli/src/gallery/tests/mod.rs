#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;
use crate::gallery::component::component_handler;
use crate::gallery::handlers::*;
use crate::gallery::pages::{discover_themes, group_components};
use crate::gallery::styles::GALLERY_CSS;
use axum::body::to_bytes;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::StatusCode;
use std::collections::BTreeMap;

fn temp_dir() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-gallery-tests-{n}"));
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
fn collect_components_groups_by_directory() {
    let dir = temp_dir();
    write_file(&dir.join("a.html"), "<p>a</p>");
    write_file(&dir.join("b.html"), "<p>b</p>");
    write_file(&dir.join("feedback/alert.html"), "<p>alert</p>");

    let components = insular::site::components::discover(&dir);
    assert_eq!(components.len(), 3);

    let grouped = group_components(&dir, &components);
    assert_eq!(grouped.get("").unwrap().len(), 2);
    assert_eq!(grouped.get("feedback").unwrap().len(), 1);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn component_group_extracts_directory() {
    assert_eq!(insular::site::components::component_group("card.html"), "");
    assert_eq!(
        insular::site::components::component_group("feedback/alert.html"),
        "feedback"
    );
    assert_eq!(
        insular::site::components::component_group("a/b/c.html"),
        "a/b"
    );
}

#[test]
fn list_variants_finds_default_and_named() {
    let dir = temp_dir();
    let component = dir.join("button.html");
    write_file(&component, "<button>{{ label }}</button>");
    write_file(&dir.join("button.preview.json"), r#"{"label":"default"}"#);
    write_file(
        &dir.join("button.preview.primary.json"),
        r#"{"label":"primary"}"#,
    );
    write_file(
        &dir.join("button.preview.disabled.json"),
        r#"{"label":"disabled"}"#,
    );

    let variants = insular::site::components::list_preview_variants(&component).unwrap();
    assert_eq!(variants.len(), 3);
    assert!(variants[0].name.is_none());
    assert_eq!(variants[1].name.as_deref(), Some("disabled"));
    assert_eq!(variants[2].name.as_deref(), Some("primary"));

    std::fs::remove_dir_all(&dir).ok();
}

mod assets;
mod component;
mod coverage;
mod handlers;
mod styles;
mod themes;
