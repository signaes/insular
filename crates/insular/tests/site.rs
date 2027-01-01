//! Integration test for the worked example in `examples/site`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use insular::{BuildOptions, Site};

/// Returns the repository root by walking up from this crate's manifest dir.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// Collects every file under `dir` into a sorted map of relative path -> bytes.
fn collect_files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    collect_files_recursive(dir, dir, &mut files);
    files
}

fn collect_files_recursive(root: &Path, current: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(current).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            collect_files_recursive(root, &path, files);
        } else {
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            files.insert(relative, fs::read(&path).unwrap());
        }
    }
}

#[test]
fn examples_site_builds_to_expected_tree() {
    let site_dir = repo_root().join("examples/site");
    let fixture_dir = repo_root().join("crates/insular/tests/fixtures/site_dist");

    let site = Site::load(&site_dir).expect("failed to load examples/site");

    let out_dir = site_dir.join("test-out");
    let _ = fs::remove_dir_all(&out_dir);

    let options = BuildOptions {
        out: Some(PathBuf::from("test-out")),
        clean: true,
        dry_run: false,
        home: None,
    };

    let report = site.build(&options).expect("failed to build examples/site");
    assert_eq!(report.pages, 2);
    assert_eq!(report.assets, 1);

    let built = collect_files(&out_dir);
    let expected = collect_files(&fixture_dir);

    assert_eq!(
        built.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>(),
        "output tree does not match fixture"
    );

    for (path, expected_bytes) in &expected {
        let built_bytes = built
            .get(path)
            .unwrap_or_else(|| panic!("missing output file {path:?}"));
        assert_eq!(built_bytes, expected_bytes, "byte mismatch in {path:?}");
    }

    fs::remove_dir_all(&out_dir).ok();
}
