#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_generate_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn generates_directory_component() {
    let dir = temp_dir();
    generate_component("my-card", &dir, GenerateOptions::default(), Output::Text).unwrap();

    assert!(dir.join("my-card/my-card.html").is_file());
    assert!(dir.join("my-card/my-card.css").is_file());
    assert!(dir.join("my-card/my-card.js").is_file());
    assert!(dir.join("my-card/my-card.preview.json").is_file());
    assert!(dir.join("my-card/tests/default.test.json").is_file());
}

#[test]
fn generates_flat_component() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            flat: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    assert!(dir.join("my-card.html").is_file());
    assert!(dir.join("my-card.css").is_file());
    assert!(dir.join("my-card.js").is_file());
    assert!(dir.join("my-card.preview.json").is_file());
    assert!(dir.join("tests/my-card/default.test.json").is_file());
}

#[test]
fn no_css_skips_stylesheet() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            no_css: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    assert!(dir.join("my-card/my-card.html").is_file());
    assert!(!dir.join("my-card/my-card.css").exists());
}

#[test]
fn no_js_skips_script() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            no_js: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    assert!(dir.join("my-card/my-card.html").is_file());
    assert!(!dir.join("my-card/my-card.js").exists());
}

mod validation;
