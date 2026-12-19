use super::*;

fn git_repo(name: &str) -> (PathBuf, String) {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_git_test_update_{name}_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    crate::git::run_git(&["init"], Some(&dir)).unwrap();
    crate::git::run_git(&["config", "user.email", "test@example.com"], Some(&dir)).unwrap();
    crate::git::run_git(&["config", "user.name", "Test"], Some(&dir)).unwrap();

    let url = format!("git+{}", dir.display());
    (dir, url)
}

fn commit_component(repo_dir: &Path, version: &str, html_content: &str, root_version: &str) {
    use crate::add::{compute_component_hash, sha256_hex};

    let files_hash = sha256_hex(html_content.as_bytes());
    let component_hash = compute_component_hash(&std::collections::BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));

    crate::add::tests::write_file(
        repo_dir,
        "manifest.json",
        &format!(r#"{{"name":"button","version":"{root_version}"}}"#),
    );
    crate::add::tests::write_file(
        repo_dir,
        &format!("dist/v{version}/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"{version}","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    crate::add::tests::write_file(
        repo_dir,
        &format!("dist/v{version}/button.html"),
        html_content,
    );

    crate::git::run_git(&["add", "."], Some(repo_dir)).unwrap();
    crate::git::run_git(
        &["commit", "-m", &format!("add v{version}")],
        Some(repo_dir),
    )
    .unwrap();
}

#[test]
fn updates_git_component_when_commit_changes() {
    let (repo_dir, url) = git_repo("update_changes");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
    crate::add::run(&url, &components_dir, None, false, Output::Text);

    commit_component(&repo_dir, "2.0.0", "<button>v2</button>", "2.0.0");

    update_one(
        "button",
        &components_dir,
        None,
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let content =
        std::fs::read_to_string(components_dir.join("button/dist/v2.0.0/button.html")).unwrap();
    assert_eq!(content, "<button>v2</button>");

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));
    assert!(!lock.components.contains_key("button@1.0.0"));
}

#[test]
fn skips_git_update_when_sha_unchanged() {
    let (repo_dir, url) = git_repo("update_unchanged");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
    crate::add::run(&url, &components_dir, None, false, Output::Text);

    update_one(
        "button",
        &components_dir,
        None,
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert_eq!(lock.components.len(), 1);
    assert!(lock.components.contains_key("button@1.0.0"));
}

#[test]
fn update_all_handles_git_component() {
    let (repo_dir, url) = git_repo("update_all_git");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
    crate::add::run(&url, &components_dir, None, false, Output::Text);
    commit_component(&repo_dir, "2.0.0", "<button>v2</button>", "2.0.0");

    super::super::all::update_all(
        &components_dir,
        None,
        &options(false, true, false),
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));
}

#[test]
fn execute_update_reports_unexpected_resolved_version() {
    let (repo_dir, url) = git_repo("update_mismatch");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
    crate::add::run(&url, &components_dir, None, false, Output::Text);

    let lock_path = LockFile::path_in(&components_dir);
    let mut lock = LockFile::load(&lock_path).unwrap();
    let old_entry = lock.components.get("button@1.0.0").unwrap().clone();
    let component_dir = components_dir.join("button");
    let operation = crate::update::execute::Operation {
        name: "button",
        component_dir: &component_dir,
        old_entry: &old_entry,
        target_version: "9.9.9",
        kind: Kind::Update,
        options: &options(false, true, false),
    };
    let err = crate::update::execute::execute_update(
        &operation,
        &mut lock,
        &components_dir,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("expected `9.9.9`"));
}
