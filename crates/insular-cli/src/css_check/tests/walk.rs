//! Tests for filesystem walking and path helpers.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::css_check::walk::*;
use std::path::{Path, PathBuf};

use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "insular-css-walk-{name}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

#[test]
fn walk_skips_build_dirs_and_sorts_css_files() {
    let dir = temp_dir("walk");
    write(&dir.join("b.css"), "b");
    write(&dir.join("a.css"), "a");
    write(&dir.join("notes.txt"), "x");
    write(&dir.join("dist/d.css"), "d");
    write(&dir.join("node_modules/e.css"), "e");
    write(&dir.join("out/f.css"), "f");
    write(&dir.join("custom-out/g.css"), "g");
    write(&dir.join("sub/h.css"), "h");

    let files = collect_css_files(&dir).unwrap();
    let names: Vec<String> = files
        .iter()
        .map(|file| relative_display(&dir, file))
        .collect();
    assert_eq!(names, vec!["a.css", "b.css", "sub/h.css"]);
    assert_eq!(
        relative_display(Path::new("/elsewhere"), &dir.join("a.css")),
        dir.join("a.css").to_string_lossy()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn walk_reports_missing_directory() {
    let missing = temp_dir("missing").join("nope");
    let err = collect_css_files(&missing).unwrap_err();
    assert!(err.to_string().contains("cannot read directory"));
}

#[test]
fn normalize_path_resolves_relative_segments() {
    assert_eq!(
        normalize_path(Path::new("a/b/../c/./d.css")),
        PathBuf::from("a/c/d.css")
    );
    assert_eq!(normalize_path(Path::new("./a")), PathBuf::from("a"));
    assert_eq!(normalize_path(Path::new(".")), PathBuf::new());
    assert_eq!(normalize_path(Path::new("../a")), PathBuf::from("../a"));
    assert_eq!(normalize_path(Path::new("/a/../b")), PathBuf::from("/b"));
}

#[cfg(unix)]
#[test]
fn walk_reports_broken_symlink_metadata_error() {
    let dir = temp_dir("symlink");
    std::os::unix::fs::symlink(dir.join("missing.css"), dir.join("broken.css")).unwrap();
    let err = collect_css_files(&dir).unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    let _ = std::fs::remove_dir_all(&dir);
}
