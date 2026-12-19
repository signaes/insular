#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;

#[test]
fn detects_git_ssh_url() {
    assert!(is_git_url("git@github.com:acme/ui.git"));
}

#[test]
fn detects_git_https_url() {
    assert!(is_git_url("https://github.com/acme/ui.git"));
}

#[test]
fn detects_canonical_git_source() {
    assert!(is_git_url(
        "git+https://github.com/acme/ui.git?path=components/button&ref=main"
    ));
}

#[test]
fn rejects_plain_https_component_url() {
    assert!(!is_git_url("https://example.com/components/button"));
}

#[test]
fn rejects_plain_local_path() {
    assert!(!is_git_url("./components/button"));
}

#[test]
fn parses_raw_ssh_url() {
    let source = parse_git_url("git@github.com:acme/ui.git").unwrap();
    assert_eq!(source.url, "git@github.com:acme/ui.git");
    assert!(source.repo_path.is_none());
    assert!(matches!(source.ref_spec, GitRef::Default));
}

#[test]
fn parses_canonical_with_path_and_branch() {
    let source =
        parse_git_url("git+https://github.com/acme/ui.git?path=components/button&branch=main")
            .unwrap();
    assert_eq!(source.url, "https://github.com/acme/ui.git");
    assert_eq!(source.repo_path, Some("components/button".to_string()));
    assert_eq!(source.ref_spec, GitRef::Branch("main".to_string()));
}

#[test]
fn parses_canonical_with_tag_and_sha_fragment() {
    let source = parse_git_url("git+https://github.com/acme/ui.git?tag=v1.0.0#abc123").unwrap();
    assert_eq!(source.url, "https://github.com/acme/ui.git");
    assert_eq!(source.ref_spec, GitRef::Tag("v1.0.0".to_string()));
}

#[test]
fn parses_canonical_with_rev() {
    let source = parse_git_url("git+https://github.com/acme/ui.git?rev=abc123").unwrap();
    assert_eq!(source.url, "https://github.com/acme/ui.git");
    assert_eq!(source.ref_spec, GitRef::Rev("abc123".to_string()));
}

#[test]
fn canonical_omits_default_ref() {
    let source = GitSource {
        url: "https://github.com/acme/ui.git".to_string(),
        repo_path: Some("components/button".to_string()),
        ref_spec: GitRef::Default,
    };
    assert_eq!(
        source.canonical(),
        "git+https://github.com/acme/ui.git?path=components/button"
    );
}

#[test]
fn canonical_includes_non_default_ref() {
    let source = GitSource {
        url: "https://github.com/acme/ui.git".to_string(),
        repo_path: None,
        ref_spec: GitRef::Tag("v1.0.0".to_string()),
    };
    assert_eq!(
        source.canonical(),
        "git+https://github.com/acme/ui.git?tag=v1.0.0"
    );
}

#[test]
fn canonical_with_revision_appends_sha_fragment() {
    let source = GitSource {
        url: "https://github.com/acme/ui.git".to_string(),
        repo_path: None,
        ref_spec: GitRef::Branch("main".to_string()),
    };
    assert_eq!(
        source.canonical_with_revision("abc123"),
        "git+https://github.com/acme/ui.git?branch=main#abc123"
    );
}

#[test]
fn git_ref_query_key_and_value_cover_all_variants() {
    assert_eq!(GitRef::Default.query_key(), "branch");
    assert_eq!(GitRef::Default.value(), None);
    assert_eq!(GitRef::Branch("main".to_string()).query_key(), "branch");
    assert_eq!(GitRef::Branch("main".to_string()).value(), Some("main"));
    assert_eq!(GitRef::Tag("v1".to_string()).query_key(), "tag");
    assert_eq!(GitRef::Tag("v1".to_string()).value(), Some("v1"));
    assert_eq!(GitRef::Rev("abc".to_string()).query_key(), "rev");
    assert_eq!(GitRef::Rev("abc".to_string()).value(), Some("abc"));
}

#[test]
fn canonical_without_params_is_just_prefixed_url() {
    let source = GitSource {
        url: "https://github.com/acme/ui.git".to_string(),
        repo_path: None,
        ref_spec: GitRef::Default,
    };
    assert_eq!(source.canonical(), "git+https://github.com/acme/ui.git");
}

#[test]
fn parses_query_edge_cases_and_decodes_values() {
    let decoded =
        parse_git_url("git+https://example.com/ui.git?path=a%2Fb%20c+d&branch=HEAD&unknown=x")
            .unwrap();
    assert_eq!(decoded.repo_path, Some("a/b c d".to_string()));
    assert_eq!(decoded.ref_spec, GitRef::Default);

    let invalid = parse_git_url("git+https://example.com/ui.git?path=%ZZ&branch=%2").unwrap();
    assert_eq!(invalid.repo_path, Some("%".to_string()));
    assert_eq!(invalid.ref_spec, GitRef::Branch("%".to_string()));

    let bare = parse_git_url("git+https://example.com/ui.git?path").unwrap();
    assert_eq!(bare.repo_path, Some(String::new()));
}

#[test]
fn parse_default_branch_handles_output_shapes() {
    use super::repo::parse_default_branch;

    assert_eq!(
        parse_default_branch("ref: refs/heads/main\tHEAD\nabc\tHEAD\n").unwrap(),
        "main"
    );
    assert_eq!(parse_default_branch("ref: trunk\tHEAD\n").unwrap(), "trunk");
    assert!(
        parse_default_branch("")
            .unwrap_err()
            .to_string()
            .contains("empty")
    );
    assert!(
        parse_default_branch("abc\tHEAD\n")
            .unwrap_err()
            .to_string()
            .contains("unexpected symref")
    );
    assert!(
        parse_default_branch("ref: refs/heads/main\n")
            .unwrap_err()
            .to_string()
            .contains("unexpected symref")
    );
}

#[test]
fn resolve_default_branch_reports_git_failure() {
    let err = resolve_default_branch("/definitely/not/a/git/repo").unwrap_err();
    assert!(err.to_string().contains("failed"));
}

#[test]
fn run_command_reports_spawn_failure() {
    let mut cmd = std::process::Command::new("insular-command-that-does-not-exist");
    let err = run_command(&mut cmd, &["arg"]).unwrap_err();
    assert!(err.to_string().contains("failed to run"));
}

#[test]
fn url_encode_escapes_reserved_bytes() {
    assert_eq!(url_encode("a b/c+d"), "a%20b/c%2Bd");
    assert_eq!(url_encode("~-._"), "~-._");
}

#[test]
fn parse_git_url_rejects_empty_url() {
    let err = parse_git_url("git+").unwrap_err();
    assert!(err.to_string().contains("git URL is empty"));
}

#[test]
fn clone_repo_default_ref_propagates_git_failure() {
    let dest = std::env::temp_dir().join(format!("insular-clone-default-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dest);
    let err = clone_repo("/definitely/not/a/repo", &GitRef::Default, &dest).unwrap_err();
    assert!(err.to_string().contains("failed"));
}

#[test]
fn run_git_reports_invalid_utf8_output() {
    let dir = std::env::temp_dir().join(format!("insular-git-utf8-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    run_git(&["init"], Some(&dir)).unwrap();
    run_git(&["config", "user.email", "test@example.com"], Some(&dir)).unwrap();
    run_git(&["config", "user.name", "Test"], Some(&dir)).unwrap();
    std::fs::write(dir.join("blob.bin"), [0xffu8, 0xfe, 0x00]).unwrap();
    run_git(&["add", "blob.bin"], Some(&dir)).unwrap();
    run_git(&["commit", "-m", "blob"], Some(&dir)).unwrap();

    let err = run_git(&["cat-file", "-p", "HEAD:blob.bin"], Some(&dir)).unwrap_err();
    assert!(err.to_string().contains("invalid UTF-8"));
    let _ = std::fs::remove_dir_all(&dir);
}
