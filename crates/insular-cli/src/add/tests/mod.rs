#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;
use crate::add::source::split_version_path;
use crate::lock::LockFile;
use crate::output::Output;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_add_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(crate) fn write_file(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn hash_of(content: &str) -> String {
    sha256_hex(content.as_bytes())
}

#[test]
fn compute_component_hash_matches_pinned_vector() {
    let files = BTreeMap::from([
        ("button.html".to_string(), "abc".to_string()),
        ("button.css".to_string(), "def".to_string()),
    ]);
    assert_eq!(
        compute_component_hash(&files),
        "sha256:83f151d6da7ab26891f988334bd2cbf415e74dfc70849c52ace5dfb5200abb8e"
    );
}

#[test]
fn split_version_path_detects_version_suffix() {
    let (base, version) = split_version_path("./components/button/v1.0.0").unwrap();
    assert_eq!(base, "./components/button");
    assert_eq!(version, Some("1.0.0".to_string()));
}

#[test]
fn split_version_path_treats_dist_as_root() {
    let (base, version) = split_version_path("./components/button/dist").unwrap();
    assert_eq!(base, "./components/button");
    assert_eq!(version, None);
}

mod as_name;
pub(crate) mod coverage;
mod dependencies;
mod git;
mod local;
mod source;
