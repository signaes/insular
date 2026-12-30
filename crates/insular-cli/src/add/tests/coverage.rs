use super::*;
use crate::add::fetch::{MAX_RESPONSE_BYTES, ResolvedSourceKind, TempDir};
use crate::add::verify::local_file_matches;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

pub(crate) fn http_response(status: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn broken_response() -> Vec<u8> {
    b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nab".to_vec()
}

pub(crate) fn serve(responses: Vec<Vec<u8>>) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        for response in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 1024];

            loop {
                let read = stream.read(&mut chunk).unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
                if request.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }

            stream.write_all(&response).unwrap();
            stream.flush().unwrap();
        }
    });
    (format!("http://{addr}"), handle)
}

fn url_source(base: &str, version: Option<&str>) -> ResolvedSource {
    ResolvedSource {
        kind: ResolvedSourceKind::Url(base.to_string()),
        version: version.map(|v| v.to_string()),
        repo_path: None,
        git_sha: None,
    }
}

#[test]
fn temp_dir_new_in_creates_and_removes_directory() {
    let base = temp_dir();
    let temp = TempDir::new_in(&base).unwrap();
    assert!(temp.path().is_dir());
    let path = temp.path().to_path_buf();
    drop(temp);
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn temp_dir_new_in_reports_creation_error() {
    let base = temp_dir();
    write_file(&base, "blocker", "x");
    let err = TempDir::new_in(&base.join("blocker")).err().unwrap();
    assert!(
        err.to_string()
            .contains("cannot create temporary directory")
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn url_resolved_source_rejects_local_path_access() {
    let source = url_source("http://127.0.0.1:1", None);
    let err = source.base_path().unwrap_err();
    assert!(err.to_string().contains("expected a local path"));
}

#[test]
fn url_fetch_file_serves_bytes_and_reports_failures() {
    let (base, handle) = serve(vec![http_response("200 OK", "hello")]);
    let source = url_source(&base, Some("1.0.0"));
    assert_eq!(source.fetch_file("1.0.0", "button.html").unwrap(), b"hello");
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("500 Server Error", "")]);
    let source = url_source(&base, Some("1.0.0"));
    let err = source.fetch_file("1.0.0", "button.html").unwrap_err();
    assert!(err.to_string().contains("cannot fetch"));
    handle.join().unwrap();

    let (base, handle) = serve(vec![broken_response()]);
    let source = url_source(&base, Some("1.0.0"));
    let err = source.fetch_file("1.0.0", "button.html").unwrap_err();
    assert!(err.to_string().contains("cannot read response"));
    handle.join().unwrap();
}

#[test]
fn url_fetch_allows_limit_and_rejects_oversized_responses() {
    let at_limit = "a".repeat(MAX_RESPONSE_BYTES);
    let (base, handle) = serve(vec![http_response("200 OK", &at_limit)]);
    let source = url_source(&base, Some("1.0.0"));
    assert_eq!(
        source.fetch_file("1.0.0", "button.html").unwrap().len(),
        MAX_RESPONSE_BYTES
    );
    handle.join().unwrap();

    let oversized = "a".repeat(MAX_RESPONSE_BYTES + 1);
    let (base, handle) = serve(vec![http_response("200 OK", &oversized)]);
    let source = url_source(&base, Some("1.0.0"));
    let err = source.fetch_file("1.0.0", "button.html").unwrap_err();
    assert!(err.to_string().contains("exceeds maximum size"));
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("200 OK", &oversized)]);
    let source = url_source(&base, None);
    let err = source.fetch_root_file("button.css").unwrap_err();
    assert!(err.to_string().contains("exceeds maximum size"));
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("200 OK", &oversized)]);
    let source = url_source(&base, None);
    let err = source.root_manifest().unwrap_err();
    assert!(err.to_string().contains("exceeds maximum size"));
    handle.join().unwrap();
}

#[test]
fn url_manifest_rejects_invalid_utf8() {
    let response =
        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n\xff\xfe".to_vec();
    let (base, handle) = serve(vec![response]);
    let source = url_source(&base, None);
    let err = source.root_manifest().unwrap_err();
    assert!(err.to_string().contains("cannot read response"));
    handle.join().unwrap();
}

#[test]
fn url_fetch_root_file_handles_ok_404_and_errors() {
    let (base, handle) = serve(vec![http_response("200 OK", "css")]);
    let source = url_source(&base, None);
    assert_eq!(
        source.fetch_root_file("button.css").unwrap(),
        Some(b"css".to_vec())
    );
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("404 Not Found", "")]);
    let source = url_source(&base, None);
    assert_eq!(source.fetch_root_file("button.css").unwrap(), None);
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("500 Server Error", "")]);
    let source = url_source(&base, None);
    let err = source.fetch_root_file("button.css").unwrap_err();
    assert!(err.to_string().contains("cannot fetch"));
    handle.join().unwrap();

    let (base, handle) = serve(vec![broken_response()]);
    let source = url_source(&base, None);
    let err = source.fetch_root_file("button.css").unwrap_err();
    assert!(err.to_string().contains("cannot read response"));
    handle.join().unwrap();
}

#[test]
fn url_manifest_readers_handle_success_and_failures() {
    let (base, handle) = serve(vec![http_response("200 OK", "{\"name\":\"a\"}")]);
    let source = url_source(&base, None);
    assert!(source.root_manifest().unwrap().contains("\"name\""));
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("500 Server Error", "")]);
    let source = url_source(&base, None);
    assert!(
        source
            .root_manifest()
            .unwrap_err()
            .to_string()
            .contains("cannot fetch")
    );
    handle.join().unwrap();

    let (base, handle) = serve(vec![broken_response()]);
    let source = url_source(&base, None);
    assert!(
        source
            .root_manifest()
            .unwrap_err()
            .to_string()
            .contains("cannot read response")
    );
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("200 OK", "{\"version\":\"1.0.0\"}")]);
    let source = url_source(&base, Some("1.0.0"));
    assert!(source.version_manifest("1.0.0").unwrap().contains("1.0.0"));
    handle.join().unwrap();

    let (base, handle) = serve(vec![http_response("500 Server Error", "")]);
    let source = url_source(&base, Some("1.0.0"));
    assert!(
        source
            .version_manifest("1.0.0")
            .unwrap_err()
            .to_string()
            .contains("cannot fetch")
    );
    handle.join().unwrap();
}

#[test]
fn local_resolved_source_errors_and_repo_path() {
    let dir = temp_dir();
    let source = ResolvedSource {
        kind: ResolvedSourceKind::Path(dir.clone()),
        version: None,
        repo_path: Some("nested".to_string()),
        git_sha: None,
    };
    let err = source.fetch_file("1.0.0", "button.html").unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    let err = source.root_manifest().unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    let err = source.version_manifest("1.0.0").unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    write_file(&dir.join("nested"), "button.html", "<button>Hi</button>");
    assert_eq!(
        source.fetch_root_file("button.html").unwrap(),
        Some(b"<button>Hi</button>".to_vec())
    );

    std::fs::create_dir_all(dir.join("nested/directory-file")).unwrap();
    let err = source.fetch_root_file("directory-file").unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn split_version_path_edge_cases() {
    assert_eq!(
        split_version_path("v1").unwrap(),
        (String::new(), Some("1".to_string()))
    );
    assert_eq!(
        split_version_path("button/v").unwrap(),
        ("button/v".to_string(), None)
    );
    assert_eq!(
        split_version_path("button/v1.0.0/").unwrap(),
        ("button".to_string(), Some("1.0.0".to_string()))
    );
    assert_eq!(split_version_path("").unwrap(), (String::new(), None));
}

#[test]
fn source_helpers_cover_git_and_non_git_variants() {
    let path = Source::parse("./components/button").unwrap();
    assert_eq!(path.canonical_with_revision("abc"), "./components/button");
    assert!(matches!(
        path.with_git_ref(crate::git::GitRef::Tag("v1".to_string())),
        Source::Path { .. }
    ));

    let git = Source::parse("git+https://example.com/ui.git?branch=main").unwrap();
    assert_eq!(git.base(), "https://example.com/ui.git");
    assert_eq!(
        git.canonical_with_revision("abc"),
        "git+https://example.com/ui.git?branch=main#abc"
    );
    let git = git.with_git_ref(crate::git::GitRef::Rev("def".to_string()));
    assert_eq!(git.canonical(), "git+https://example.com/ui.git?rev=def");
}

#[test]
fn parse_manifest_and_version_manifest_report_errors() {
    let cases = [
        ("[]", "manifest must be a JSON object"),
        (r#"{"version":"1"}"#, "missing `name`"),
        (r#"{"name":1,"version":"1"}"#, "`name` must be a string"),
        (r#"{"name":"a"}"#, "missing `version`"),
        (r#"{"name":"a","version":1}"#, "`version` must be a string"),
        (
            r#"{"name":"a","version":"1","dependencies":"x"}"#,
            "`dependencies` must be an array",
        ),
        (
            r#"{"name":"a","version":"1","dependencies":[1]}"#,
            "dependency at index 0 must be a string",
        ),
    ];
    for (source, expected) in cases {
        let err = parse_manifest(source).unwrap_err();
        assert!(err.to_string().contains(expected), "{err}");
    }

    let version_cases = [
        ("[]", "version manifest must be a JSON object"),
        (r#"{"version":"1","hash":"h","files":{}}"#, "missing `name`"),
        (
            r#"{"name":1,"version":"1","hash":"h","files":{}}"#,
            "`name` must be a string",
        ),
        (r#"{"name":"a","hash":"h","files":{}}"#, "missing `version`"),
        (
            r#"{"name":"a","version":1,"hash":"h","files":{}}"#,
            "`version` must be a string",
        ),
        (r#"{"name":"a","version":"1","files":{}}"#, "missing `hash`"),
        (
            r#"{"name":"a","version":"1","hash":1,"files":{}}"#,
            "`hash` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h"}"#,
            "missing `files`",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":[]}"#,
            "`files` must be an object",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":{"a":1}}"#,
            "hash for `a` must be a string",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":{},"dependencies":"x"}"#,
            "`dependencies` must be an array",
        ),
        (
            r#"{"name":"a","version":"1","hash":"h","files":{},"dependencies":[1]}"#,
            "dependency at index 0 must be a string",
        ),
    ];
    for (source, expected) in version_cases {
        let err = parse_version_manifest(source).err().unwrap();
        assert!(err.to_string().contains(expected), "{err}");
    }

    let resolved = parse_version_manifest(
        r#"{"name":"a","version":"1","hash":"h","files":{"a.html":"x"},"dependencies":["b"]}"#,
    )
    .unwrap();
    assert_eq!(resolved.name, "a");
    assert_eq!(resolved.version, "1");
    assert_eq!(resolved.component_hash, "h");
    assert_eq!(resolved.files.get("a.html").map(String::as_str), Some("x"));
    assert_eq!(resolved.dependencies, vec!["b".to_string()]);
}

#[test]
fn version_manifest_rejects_unsafe_file_names() {
    let cases = [
        "../escape.html",
        "a/../../escape.html",
        "/etc/passwd",
        "a\\b.html",
        "",
        ".",
        "./button.html",
    ];

    for file_name in cases {
        let encoded = serde_json::to_string(file_name).unwrap();
        let source =
            format!(r#"{{"name":"a","version":"1","hash":"h","files":{{{encoded}:"x"}}}}"#);
        let err = parse_version_manifest(&source).err().unwrap();
        assert!(
            err.to_string().contains("must be a relative path"),
            "unexpected error for {file_name:?}: {err}"
        );
    }
}

#[test]
fn resolve_manifests_rejects_version_mismatch() {
    let dir = temp_dir();
    write_file(
        &dir,
        "dist/v1.0.0/manifest.json",
        r#"{"name":"button","version":"2.0.0","hash":"h","files":{}}"#,
    );
    let source = ResolvedSource {
        kind: ResolvedSourceKind::Path(dir.clone()),
        version: Some("1.0.0".to_string()),
        repo_path: None,
        git_sha: None,
    };
    let err = resolve_manifests(&source).err().unwrap();
    assert!(err.to_string().contains("claims version `2.0.0`"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn write_source_component(
    dir: &Path,
    name: &str,
    version: &str,
    html: &str,
    extra_manifest: &str,
) -> String {
    let files_hash = hash_of(html);
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));
    write_file(
        dir,
        "manifest.json",
        &format!(r#"{{"name":"{name}","version":"{version}"{extra_manifest}}}"#),
    );
    write_file(
        dir,
        &format!("dist/v{version}/manifest.json"),
        &format!(
            r#"{{"name":"{name}","version":"{version}","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}{extra_manifest}}}"#
        ),
    );
    write_file(&dir.join(format!("dist/v{version}")), "button.html", html);
    component_hash
}

#[test]
fn adds_tsx_component_from_url() {
    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"button\", transitions: {}, render: () => <button>Hi</button> });\n";
    let files_hash = hash_of(tsx);
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.tsx".to_string(),
        files_hash.clone(),
    )]));
    let root_manifest = r#"{"name":"button","version":"1.0.0"}"#;
    let version_manifest = format!(
        r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.tsx":"{files_hash}"}}}}"#
    );
    let (base, _handle) = serve(vec![
        http_response("200 OK", root_manifest),
        http_response("200 OK", &version_manifest),
        http_response("200 OK", tsx),
    ]);
    let components_dir = temp_dir();

    crate::add::run(
        &format!("{base}/components/button"),
        &components_dir,
        None,
        false,
        Output::Text,
    );

    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/button.tsx")).unwrap(),
        tsx
    );
    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@1.0.0"));
    let _ = std::fs::remove_dir_all(&components_dir);
}

#[test]
fn add_run_covers_dry_run_skipped_and_error_paths() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    write_source_component(&source_dir, "button", "1.0.0", "<button></button>", "");
    let source = source_dir.to_string_lossy().to_string();

    assert_eq!(
        crate::add::run(&source, &components_dir, None, true, Output::Text),
        ExitCode::SUCCESS
    );
    assert!(!components_dir.join("button").exists());

    assert_eq!(
        crate::add::run(&source, &components_dir, None, false, Output::Text),
        ExitCode::SUCCESS
    );
    assert_eq!(
        crate::add::run(&source, &components_dir, None, false, Output::Json),
        ExitCode::SUCCESS
    );

    let bad = crate::add::run("missing-source", &components_dir, None, false, Output::Text);
    assert_eq!(bad, ExitCode::FAILURE);
}

#[test]
fn add_run_prints_already_installed_dependencies() {
    let registry = temp_dir();
    let components_dir = temp_dir();
    let icon_files_hash = hash_of("<i></i>");
    let icon_hash = compute_component_hash(&BTreeMap::from([(
        "icon.html".to_string(),
        icon_files_hash.clone(),
    )]));
    write_file(
        &registry,
        "icon/manifest.json",
        r#"{"name":"icon","version":"1.0.0"}"#,
    );
    write_file(
        &registry,
        "icon/dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"icon","version":"1.0.0","hash":"{icon_hash}","files":{{"icon.html":"{icon_files_hash}"}}}}"#
        ),
    );
    write_file(&registry.join("icon/dist/v1.0.0"), "icon.html", "<i></i>");

    let icon_url = registry.join("icon").to_string_lossy().to_string();
    write_source_component(
        &registry.join("button"),
        "button",
        "1.0.0",
        "<button></button>",
        &format!(r#","dependencies":["{icon_url}"]"#),
    );
    write_source_component(
        &registry.join("card"),
        "card",
        "1.0.0",
        "<card></card>",
        &format!(r#","dependencies":["{icon_url}"]"#),
    );

    let button = registry.join("button").to_string_lossy().to_string();
    let card = registry.join("card").to_string_lossy().to_string();
    assert_eq!(
        crate::add::run(&button, &components_dir, None, false, Output::Text),
        ExitCode::SUCCESS
    );
    assert_eq!(
        crate::add::run(&card, &components_dir, None, false, Output::Text),
        ExitCode::SUCCESS
    );

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(
        lock.components["icon@1.0.0"]
            .dependents
            .contains(&"card@1.0.0".to_string())
    );
}

#[test]
fn install_reports_component_hash_and_write_errors() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    let files_hash = hash_of("<button></button>");
    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"wrong","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(
        &source_dir.join("dist/v1.0.0"),
        "button.html",
        "<button></button>",
    );
    let err = add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("component hash mismatch"));

    let source2 = temp_dir();
    let components2 = temp_dir();
    write_source_component(&source2, "button", "1.0.0", "<button></button>", "");
    std::fs::create_dir_all(components2.join("button/dist/v1.0.0/button.html")).unwrap();
    let err = add_component(
        &source2.to_string_lossy(),
        &components2,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let source3 = temp_dir();
    let components3 = temp_dir();
    write_source_component(&source3, "button", "1.0.0", "<button></button>", "");
    write_file(&components3, "button/dist", "blocker");
    let err = add_component(
        &source3.to_string_lossy(),
        &components3,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot create"));

    let source4 = temp_dir();
    let components4 = temp_dir();
    write_source_component(&source4, "button", "1.0.0", "<button></button>", "");
    std::fs::create_dir_all(components4.join("button/manifest.json")).unwrap();
    let err = add_component(
        &source4.to_string_lossy(),
        &components4,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let source5 = temp_dir();
    let components5 = temp_dir();
    write_source_component(&source5, "button", "1.0.0", "<button></button>", "");
    std::fs::create_dir_all(components5.join("button/dist/v1.0.0/manifest.json")).unwrap();
    let err = add_component(
        &source5.to_string_lossy(),
        &components5,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let source6 = temp_dir();
    let components6 = temp_dir();
    let files_hash = hash_of("<button></button>");
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));
    write_file(
        &source6,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source6,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}","missing.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(
        &source6.join("dist/v1.0.0"),
        "button.html",
        "<button></button>",
    );
    let err = add_component(
        &source6.to_string_lossy(),
        &components6,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    let _ = std::fs::remove_dir_all(&source_dir);
    let _ = std::fs::remove_dir_all(&components_dir);
    let _ = std::fs::remove_dir_all(&source2);
    let _ = std::fs::remove_dir_all(&components2);
    let _ = std::fs::remove_dir_all(&source3);
    let _ = std::fs::remove_dir_all(&components3);
    let _ = std::fs::remove_dir_all(&source4);
    let _ = std::fs::remove_dir_all(&components4);
    let _ = std::fs::remove_dir_all(&source5);
    let _ = std::fs::remove_dir_all(&components5);
    let _ = std::fs::remove_dir_all(&source6);
    let _ = std::fs::remove_dir_all(&components6);
}

#[test]
fn local_file_matches_covers_read_error_force_and_hash_match() {
    let dir = temp_dir();
    let path = dir.join("button.html");
    std::fs::write(&path, "<button></button>").unwrap();
    let hash = hash_of("<button></button>");
    assert!(local_file_matches(&path, &hash, false, "1.0.0", "button").unwrap());
    assert!(!local_file_matches(&path, "other", true, "1.0.0", "button").unwrap());
    assert!(
        local_file_matches(&path, "other", false, "1.0.0", "button")
            .unwrap_err()
            .to_string()
            .contains("different hash")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let err = local_file_matches(&path, &hash, false, "1.0.0", "button").unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parent_not_in_dependents_covers_all_branches() {
    use crate::add::install::parent_not_in_dependents;

    assert_eq!(parent_not_in_dependents(None, &[]), None);
    assert_eq!(
        parent_not_in_dependents(Some("p@1"), &["p@1".to_string()]),
        None
    );
    assert_eq!(
        parent_not_in_dependents(Some("p@1"), &["other@1".to_string()]),
        Some("p@1".to_string())
    );
}

#[test]
fn add_lock_helpers_cover_matching_dependents_and_manifests() {
    use crate::add::lock::{
        ExistingEntry, VersionManifest, add_dependent, find_existing_by_source,
    };

    let mut lock = LockFile::empty();
    let source = Source::parse("./components/button").unwrap();
    assert!(find_existing_by_source(&lock, &source, None).is_none());

    lock.add_component(
        crate::lock::LockEntry {
            name: "button".to_string(),
            version: "1.0.0".to_string(),
            source: "./components/button".to_string(),
            revision: None,
            hash: "h".to_string(),
            dependents: Vec::new(),
        },
        &[],
    );
    let found = find_existing_by_source(&lock, &source, None).unwrap();
    assert_eq!(found.key, "button@1.0.0");
    let named = find_existing_by_source(&lock, &source, Some("other"));
    assert!(named.is_none());

    add_dependent(&mut lock, "missing@1.0.0", "parent@1.0.0");
    add_dependent(&mut lock, "button@1.0.0", "parent@1.0.0");
    add_dependent(&mut lock, "button@1.0.0", "parent@1.0.0");
    assert_eq!(lock.components["button@1.0.0"].dependents.len(), 1);

    let manifest = VersionManifest {
        name: "a".to_string(),
        version: "1".to_string(),
        hash: "h".to_string(),
        files: BTreeMap::from([("a.html".to_string(), "x".to_string())]),
        dependencies: vec!["b".to_string()],
    };
    let json = manifest.to_json();
    assert!(json.contains("\"dependencies\":[\"b\"]"));

    let entry = ExistingEntry {
        key: "button@1.0.0".to_string(),
        name: "button".to_string(),
        version: "1.0.0".to_string(),
        source: "./components/button".to_string(),
    };
    assert_eq!(entry.key, "button@1.0.0");
    assert_eq!(entry.name, "button");
    assert_eq!(entry.version, "1.0.0");
    assert_eq!(entry.source, "./components/button");
}
