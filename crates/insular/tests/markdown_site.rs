//! Snapshot test for components rendered inside markdown content pages.

use std::fs;
use std::path::{Path, PathBuf};

use insular::{BuildOptions, Site};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();

    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let source = entry.path();
        let destination = to.join(entry.file_name());

        if source.is_dir() {
            copy_tree(&source, &destination);
        } else {
            fs::copy(&source, &destination).unwrap();
        }
    }
}

#[test]
fn markdown_component_site_matches_snapshot() {
    let fixtures = repo_root().join("crates/insular/tests/fixtures");
    let source = fixtures.join("markdown_site");
    let temp = std::env::temp_dir().join(format!(
        "insular-markdown-site-snapshot-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&temp);
    copy_tree(&source, &temp);

    let site = Site::load(&temp).expect("failed to load markdown fixture site");
    let report = site
        .build(&BuildOptions::default())
        .expect("failed to build markdown fixture site");

    assert_eq!(report.islands, 1);
    assert!(report.out.join("islands/counter.view.js").exists());
    assert!(report.out.join("islands/counter.css").exists());
    assert!(report.out.join("islands/counter.js").exists());

    let built = fs::read_to_string(report.out.join("demo/index.html")).unwrap();
    let expected =
        fs::read_to_string(fixtures.join("markdown_site_expected/demo/index.html")).unwrap();
    assert_eq!(built, expected);

    let _ = fs::remove_dir_all(&temp);
}
