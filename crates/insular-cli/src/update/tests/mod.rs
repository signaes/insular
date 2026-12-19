#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;
use crate::add;
use crate::lock::LockFile;
use crate::output::Output;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_update_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn hash_of(content: &str) -> String {
    add::sha256_hex(content.as_bytes())
}

fn component_hash(files: &[(String, String)]) -> String {
    let map: std::collections::BTreeMap<String, String> = files.iter().cloned().collect();
    add::compute_component_hash(&map)
}

fn options(force: bool, yes: bool, dry_run: bool) -> Options {
    Options {
        git_ref: None,
        force,
        yes,
        dry_run,
    }
}

fn package_component(dir: &Path, version: &str) {
    let files_hash = hash_of("<button></button>");
    let hash = component_hash(&[("button.html".to_string(), files_hash.clone())]);
    write_file(
        dir,
        &format!("dist/v{version}/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"{version}","hash":"{hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(
        &dir.join(format!("dist/v{version}")),
        "button.html",
        "<button></button>",
    );
    write_file(
        dir,
        "manifest.json",
        &format!(r#"{{"name":"button","version":"{version}"}}"#),
    );
}

fn add_button(components_dir: &Path, registry: &Path, version: &str) {
    write_file(
        registry,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    package_component(registry, version);

    add::run(
        &registry.to_string_lossy(),
        components_dir,
        None,
        false,
        Output::Text,
    );
}

mod all;
mod coverage;
mod downgrade;
mod git;
mod update;
