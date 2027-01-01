//! Tests for the template analyzer, grouped by responsibility.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

mod aliases;
mod bridge;
mod component;
mod directives;
mod element;
mod helper_import;
mod import;
mod import_duplicates;
mod manifest;
mod motion;
mod page;
mod props;
mod salt;
mod salt_actions;
mod svg_import;
mod validation;
mod versioned;

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::template::ast::Node;
use crate::template::salt::SaltArg;

use super::*;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn make_temp() -> std::path::PathBuf {
    let n = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular-test-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(dir: &std::path::Path, name: &str, content: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(content.as_bytes()).unwrap();
}
