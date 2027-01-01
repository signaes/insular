use super::*;

fn git_repo(name: &str) -> (PathBuf, String) {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_git_test_{name}_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    crate::git::run_git(&["init"], Some(&dir)).unwrap();
    crate::git::run_git(&["config", "user.email", "test@example.com"], Some(&dir)).unwrap();
    crate::git::run_git(&["config", "user.name", "Test"], Some(&dir)).unwrap();

    let url = format!("git+{}", dir.display());
    (dir, url)
}

fn commit_component(repo_dir: &Path, version: &str, html_content: &str, root_version: &str) {
    let files_hash = hash_of(html_content);
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));

    write_file(
        repo_dir,
        "manifest.json",
        &format!(r#"{{"name":"button","version":"{root_version}"}}"#),
    );
    write_file(
        repo_dir,
        &format!("dist/v{version}/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"{version}","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(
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

fn commit_tsx_component(repo_dir: &Path, version: &str, tsx_content: &str) {
    let files_hash = hash_of(tsx_content);
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.tsx".to_string(),
        files_hash.clone(),
    )]));

    write_file(
        repo_dir,
        "manifest.json",
        &format!(r#"{{"name":"button","version":"{version}"}}"#),
    );
    write_file(
        repo_dir,
        &format!("dist/v{version}/manifest.json"),
        &format!(
            r#"{{"name":"button","version":"{version}","hash":"{component_hash}","files":{{"button.tsx":"{files_hash}"}}}}"#
        ),
    );
    write_file(
        repo_dir,
        &format!("dist/v{version}/button.tsx"),
        tsx_content,
    );

    crate::git::run_git(&["add", "."], Some(repo_dir)).unwrap();
    crate::git::run_git(
        &["commit", "-m", &format!("add tsx v{version}")],
        Some(repo_dir),
    )
    .unwrap();
}

fn commit_root_files(repo_dir: &Path) {
    write_file(repo_dir, "button.html", "<button>Click me</button>");
    write_file(repo_dir, "button.css", "button { color: red; }");
    write_file(repo_dir, "button.ts", "export function init() {}");

    crate::git::run_git(&["add", "."], Some(repo_dir)).unwrap();
    crate::git::run_git(&["commit", "-m", "root files"], Some(repo_dir)).unwrap();
}

#[test]
fn adds_component_from_git_repo_default_branch() {
    let (repo_dir, url) = git_repo("add_default");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");

    add_component(&url, &components_dir, None, false, Output::Text).unwrap();

    assert!(components_dir.join("button/manifest.json").is_file());
    assert!(
        components_dir
            .join("button/dist/v1.0.0/button.html")
            .is_file()
    );

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    let entry = lock.components.get("button@1.0.0").unwrap();
    assert!(entry.source.starts_with(&url));
    assert!(entry.source.contains('#'));
    assert!(entry.revision.as_ref().unwrap().len() >= 7);
}

#[test]
fn adds_component_from_git_repo_with_tag() {
    let (repo_dir, url) = git_repo("add_tag");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button>v1</button>", "1.0.0");
    crate::git::run_git(&["tag", "v1.0.0"], Some(&repo_dir)).unwrap();
    commit_component(&repo_dir, "2.0.0", "<button>v2</button>", "2.0.0");

    let source = format!("{url}?tag=v1.0.0");
    add_component(&source, &components_dir, None, false, Output::Text).unwrap();

    let content =
        std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/button.html")).unwrap();
    assert_eq!(content, "<button>v1</button>");
    assert!(!components_dir.join("button/dist/v2.0.0").exists());
}

#[test]
fn adds_component_from_git_repo_with_path() {
    let (repo_dir, url) = git_repo("add_path");
    let components_dir = temp_dir();

    commit_component(
        &repo_dir.join("components/button"),
        "1.0.0",
        "<button></button>",
        "1.0.0",
    );

    let source = format!("{url}?path=components/button");
    add_component(&source, &components_dir, None, false, Output::Text).unwrap();

    assert!(components_dir.join("button/manifest.json").is_file());
    assert!(
        components_dir
            .join("button/dist/v1.0.0/button.html")
            .is_file()
    );
}

#[test]
fn clones_component_from_git_repo() {
    let (repo_dir, url) = git_repo("clone");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");
    commit_root_files(&repo_dir);

    let code = crate::clone::run(&url, &components_dir, None, false, Output::Text);
    assert_eq!(code, std::process::ExitCode::SUCCESS);

    assert!(components_dir.join("button/button.html").is_file());
    assert!(components_dir.join("button/button.css").is_file());
    assert!(components_dir.join("button/button.ts").is_file());
    assert!(!components_dir.join("button/manifest.json").exists());
}

#[test]
fn adds_component_from_git_repo_with_rev() {
    let (repo_dir, url) = git_repo("add_rev");
    let components_dir = temp_dir();

    commit_component(&repo_dir, "1.0.0", "<button>v1</button>", "1.0.0");
    let sha = crate::git::run_git(&["rev-parse", "HEAD"], Some(&repo_dir)).unwrap();
    let sha = sha.trim().to_string();
    commit_component(&repo_dir, "2.0.0", "<button>v2</button>", "2.0.0");

    let source = format!("{url}?rev={sha}");
    add_component(&source, &components_dir, None, false, Output::Text).unwrap();

    let content =
        std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/button.html")).unwrap();
    assert_eq!(content, "<button>v1</button>");
}

#[test]
fn adds_tsx_component_from_git_repo() {
    let (repo_dir, url) = git_repo("add_tsx");
    let components_dir = temp_dir();
    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"button\", transitions: {}, render: () => <button>Hi</button> });\n";

    commit_tsx_component(&repo_dir, "1.0.0", tsx);
    add_component(&url, &components_dir, None, false, Output::Text).unwrap();

    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/button.tsx")).unwrap(),
        tsx
    );
    assert!(components_dir.join("button/manifest.json").is_file());
}

#[test]
fn clones_tsx_component_from_git_repo() {
    let (repo_dir, url) = git_repo("clone_tsx");
    let components_dir = temp_dir();
    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"button\", transitions: {}, render: () => <button>Hi</button> });\n";

    commit_tsx_component(&repo_dir, "1.0.0", tsx);
    write_file(&repo_dir, "button.tsx", tsx);
    write_file(&repo_dir, "button.css", "button { color: red; }");
    crate::git::run_git(&["add", "."], Some(&repo_dir)).unwrap();
    crate::git::run_git(&["commit", "-m", "root tsx"], Some(&repo_dir)).unwrap();

    let code = crate::clone::run(&url, &components_dir, Some("forked"), false, Output::Text);
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    assert_eq!(
        std::fs::read_to_string(components_dir.join("forked/forked.tsx")).unwrap(),
        tsx
    );
    assert!(components_dir.join("forked/forked.css").is_file());
}

#[test]
fn rejects_missing_git_path() {
    let (repo_dir, url) = git_repo("add_missing_path");
    let components_dir = temp_dir();
    commit_component(&repo_dir, "1.0.0", "<button></button>", "1.0.0");

    let source = format!("{url}?path=does/not/exist");
    let err = add_component(&source, &components_dir, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("does not exist"));
}

#[test]
fn adds_and_clones_components_with_sidecar_from_git_repo() {
    let (repo_dir, url) = git_repo("sidecar");
    let components_dir = temp_dir();
    let types = "export type Props = { label: string };\n";

    let html_hash = hash_of("<button></button>");
    let types_hash = hash_of(types);
    let component_hash = compute_component_hash(&BTreeMap::from([
        ("button.html".to_string(), html_hash.clone()),
        ("types.ts".to_string(), types_hash.clone()),
    ]));
    write_file(
        &repo_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &repo_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{html_hash}","types.ts":"{types_hash}"}}}}"#
        ),
    );
    write_file(&repo_dir, "dist/v1.0.0/button.html", "<button></button>");
    write_file(&repo_dir, "dist/v1.0.0/types.ts", types);
    write_file(&repo_dir, "button.html", "<button></button>");
    write_file(&repo_dir, "types.ts", types);
    crate::git::run_git(&["add", "."], Some(&repo_dir)).unwrap();
    crate::git::run_git(&["commit", "-m", "sidecar component"], Some(&repo_dir)).unwrap();

    add_component(&url, &components_dir, None, false, Output::Text).unwrap();
    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/types.ts")).unwrap(),
        types
    );

    let clone_dir = temp_dir();
    let code = crate::clone::run(&url, &clone_dir, Some("forked"), false, Output::Text);
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    assert_eq!(
        std::fs::read_to_string(clone_dir.join("forked/types.ts")).unwrap(),
        types
    );
    let _ = std::fs::remove_dir_all(&components_dir);
    let _ = std::fs::remove_dir_all(&clone_dir);
}
